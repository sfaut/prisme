import { describe, expect, it } from 'vitest'

import { WRITE_KIND_GROUPS, WRITE_KIND_STATEMENTS, writeKindTooltip } from '../writeKinds'

describe('kinds of write', () => {
  it('groups every kind once, in the order of the server', () => {
    expect(WRITE_KIND_GROUPS.flatMap((group) => group.kinds.map(({ kind }) => kind))).toEqual(
      Object.keys(WRITE_KIND_STATEMENTS),
    )
  })

  it('tells in the tooltip what else a kind allows', () => {
    expect(writeKindTooltip('create_view')).toEqual({
      title: 'CREATE [OR REPLACE] VIEW',
      description: 'Aussi ALTER VIEW, et les vues matérialisées (PostgreSQL)',
    })
    expect(writeKindTooltip('rename_table')).toEqual({
      title: 'RENAME TABLE',
      description: undefined,
    })
    expect(writeKindTooltip('rename_temporary_table').title).toBe(
      'RENAME TABLE sur des tables temporaires',
    )
  })

  it('names in the tooltip the engines a kind concerns', () => {
    expect(writeKindTooltip('rename_table', ['mysql', 'mariadb']).description).toBe(
      'Pour MySQL et MariaDB',
    )
    expect(writeKindTooltip('drop_view', ['mysql', 'sqlite', 'postgresql']).description).toBe(
      'Aussi DROP MATERIALIZED VIEW (PostgreSQL)\nPour MySQL, SQLite et PostgreSQL',
    )
    expect(writeKindTooltip('attach', ['sqlite']).description?.split('\n')[1]).toBe('Pour SQLite')
  })

  it('names no engine in the labels of the groups', () => {
    const engines = /MySQL|MariaDB|SQLite|DuckDB|PostgreSQL/
    expect(WRITE_KIND_GROUPS.filter((group) => engines.test(group.label))).toEqual([])
  })
})
