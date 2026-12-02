import { describe, expect, it } from 'vitest'

import type { FilesRules } from '@/api/generated/FilesRules'

import { filesRulesOf, isMainName, isTakenName, sameName } from '../filesRules'
import { MYSQL_CAPABILITIES } from './capabilities'

/**
 * Rules of SQLite, as its driver gives them.
 */
const SQLITE_RULES: FilesRules = {
  main_name: 'main',
  reserved_names: ['temp'],
  attached_max: 10,
  names_ignore_case: true,
  statistics: true,
}

describe('filesRules', () => {
  it('finds the rules of an engine among those read', () => {
    const engines = [
      { engine: 'mysql' as const, flavors: [], capabilities: MYSQL_CAPABILITIES },
      {
        engine: 'sqlite' as const,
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
    expect(isMainName(SQLITE_RULES, 'MAIN')).toBe(true)
    expect(isTakenName(SQLITE_RULES, 'Temp')).toBe(true)
    expect(isTakenName(SQLITE_RULES, 'ref')).toBe(false)
  })
})
