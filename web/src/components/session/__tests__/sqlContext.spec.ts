import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { reactive, ref } from 'vue'

import { MYSQL_CAPABILITIES } from '@/api/__tests__/capabilities'
import { type QueryTab, initialState } from '@/api/querySession/state'

import { useSqlContext } from '../sqlContext'

beforeEach(() => setActivePinia(createPinia()))

describe('useSqlContext', () => {
  it('gives the editor the defaults of an unknown server, then those of the session', () => {
    const state = reactive(initialState())
    const { editorProps, dialectOptions } = useSqlContext(state, () => 1, ref('SELECT 1'))
    expect(editorProps.value).toMatchObject({
      flavor: 'mysql',
      version: null,
      schemas: [],
      level: 'database',
      defaultSchema: null,
      engineErrors: [],
    })

    state.server = {
      flavor: 'mariadb',
      version: '11.4.13-MariaDB',
      ansi_quotes: true,
      no_backslash_escapes: false,
      oldest_supported: null,
      capabilities: MYSQL_CAPABILITIES,
    }
    state.namespace = ['sales', 'public']
    expect(dialectOptions.value).toEqual({ ansi_quotes: true, no_backslash_escapes: false })
    expect(editorProps.value).toMatchObject({
      flavor: 'mariadb',
      version: '11.4.13-MariaDB',
      defaultSchema: 'public',
    })
  })

  it('gives the errors of the last batch, as long as their query is in the text', () => {
    const state = reactive(initialState())
    /**
     * Tab whose query the engine refused at its eighth character.
     */
    const refused = (batch: number, message: string) =>
      ({
        batch,
        sql: 'SELECT nope',
        start: 0,
        errorAt: 8,
        error: { answer: { text: `${message}\nLINE 1: SELECT nope` } },
      }) as QueryTab
    state.batch = 2
    state.tabs = [refused(1, 'former batch'), refused(2, 'column "nope" does not exist')]
    const sql = ref('SELECT nope')
    const { editorProps } = useSqlContext(state, () => 1, sql)
    expect(editorProps.value.engineErrors).toEqual([
      { at: 7, message: 'column "nope" does not exist' },
    ])

    sql.value = 'SELECT 1'
    expect(editorProps.value.engineErrors).toEqual([])
  })
})
