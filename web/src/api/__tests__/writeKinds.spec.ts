import { describe, expect, it } from 'vitest'

import type { WriteKindStatement } from '../generated/WriteKindStatement'
import { WRITE_KIND_GROUPS, WRITE_KIND_STATEMENTS, writeKindTooltip } from '../writeKinds'

/**
 * Statements of the catalog, as the server serves them
 * (`GET /api/write-kinds`), in part.
 */
const CATALOG: WriteKindStatement[] = [
  { statement: 'DELETE', kinds: ['delete'], flavors: ['mysql', 'mariadb', 'sqlite'], title: true },
  { statement: 'DELETE … JOIN', kinds: ['delete'], flavors: ['mysql', 'mariadb'], title: false },
  { statement: 'DELETE HISTORY', kinds: ['delete'], flavors: ['mariadb'], title: false },
  {
    statement: 'REPLACE',
    kinds: ['insert', 'delete'],
    flavors: ['mysql', 'mariadb'],
    title: false,
  },
  { statement: 'REPLACE', kinds: ['insert', 'delete'], flavors: ['sqlite'], title: false },
  {
    statement: 'UPDATE OR REPLACE',
    kinds: ['update', 'delete'],
    flavors: ['sqlite'],
    title: false,
  },
  { statement: 'DROP INDEX', kinds: ['alter_table'], flavors: ['mysql'], title: false },
  { statement: 'DROP INDEX', kinds: ['alter_table'], flavors: ['sqlite'], title: false },
  { statement: 'ALTER TABLE', kinds: ['alter_table'], flavors: ['mysql', 'sqlite'], title: true },
]

describe('kinds of write', () => {
  it('groups every kind once, in the order of the server', () => {
    expect(WRITE_KIND_GROUPS.flatMap((group) => group.kinds.map(({ kind }) => kind))).toEqual(
      Object.keys(WRITE_KIND_STATEMENTS),
    )
  })

  it('gives in the tooltip the statement of a kind and its remark', () => {
    expect(writeKindTooltip('drop_schema')).toEqual({
      title: 'DROP SCHEMA',
      description: 'Supprime aussi tout ce que le schéma contient',
    })
    expect(writeKindTooltip('rename_table')).toEqual({
      title: 'RENAME TABLE',
      description: undefined,
    })
  })

  it('lists the statements of the catalog, alone, then with other switches, then the engines', () => {
    expect(writeKindTooltip('delete', CATALOG).description?.split('\n')).toEqual([
      'Tables temporaires comprises',
      'Aussi : DELETE … JOIN (MySQL, MariaDB), DELETE HISTORY (MariaDB)',
      'Avec INSERT : REPLACE',
      'Avec UPDATE : UPDATE OR REPLACE (SQLite)',
      'Pour MySQL, MariaDB et SQLite',
    ])
  })

  it('writes a statement once, without its engines when they are all those of the switch', () => {
    expect(writeKindTooltip('alter_table', CATALOG).description).toBe(
      'Aussi : DROP INDEX\nPour MySQL et SQLite',
    )
  })

  it('names no engine in the labels of the groups', () => {
    const engines = /MySQL|MariaDB|SQLite|DuckDB|PostgreSQL/
    expect(WRITE_KIND_GROUPS.filter((group) => engines.test(group.label))).toEqual([])
  })
})
