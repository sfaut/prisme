import { describe, expect, it } from 'vitest'

import type { FilesRules } from '@/api/generated/FilesRules'

import { filesRulesOf, isTakenName, sameName } from '../filesRules'
import { MYSQL_CAPABILITIES } from './capabilities'

/**
 * Rules of SQLite, as its driver gives them.
 */
const SQLITE_RULES: FilesRules = {
  reserved_names: ['temp'],
  attached_max: 10,
  names_ignore_case: true,
  statistics: true,
  file_formats: [],
  database_extensions: [],
}

describe('filesRules', () => {
  it('finds the rules of an engine among those read', () => {
    const engines = [
      {
        engine: 'mysql' as const,
        built: true,
        notebooks: false,
        flavors: [],
        capabilities: MYSQL_CAPABILITIES,
      },
      {
        engine: 'sqlite' as const,
        built: true,
        notebooks: false,
        flavors: [],
        capabilities: { ...MYSQL_CAPABILITIES, files: SQLITE_RULES },
      },
    ]
    expect(filesRulesOf(engines, 'sqlite')).toBe(SQLITE_RULES)
    expect(filesRulesOf(engines, 'mysql')).toBeNull()
    expect(filesRulesOf(null, 'sqlite')).toBeNull()
  })

  it('compares the names as the engine does', () => {
    expect(sameName(SQLITE_RULES, 'Ref', 'ref')).toBe(true)
    expect(sameName({ ...SQLITE_RULES, names_ignore_case: false }, 'Ref', 'ref')).toBe(false)
  })

  it('tells the names the engine takes', () => {
    expect(isTakenName(SQLITE_RULES, 'main', 'MAIN')).toBe(true)
    expect(isTakenName(SQLITE_RULES, 'main', 'Temp')).toBe(true)
    expect(isTakenName(SQLITE_RULES, 'main', 'ref')).toBe(false)
    // DuckDB names its main database after its file.
    expect(isTakenName({ ...SQLITE_RULES, reserved_names: [] }, 'shop', 'Shop')).toBe(true)
  })
})
