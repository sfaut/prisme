import { flushPromises, mount } from '@vue/test-utils'
import { MYSQL_CAPABILITIES } from '@/api/__tests__/capabilities'
import { describe, expect, it, vi } from 'vitest'
import { reactive } from 'vue'

import type { EngineInfo } from '@/api/generated/EngineInfo'

import ConnectionFormFiles from '../ConnectionFormFiles.vue'
import { type ConnectionForm, emptyForm } from '../connectionForm'

const api = vi.hoisted(() => ({
  fetchEngines: vi.fn<() => Promise<EngineInfo[]>>(),
}))
vi.mock('@/api/engines', () => api)

/**
 * SQLite as the server lists it: two pragmas of the connection allowed.
 */
const SQLITE: EngineInfo = {
  engine: 'sqlite',
  built: true,
  notebooks: false,
  flavors: ['sqlite'],
  capabilities: { ...MYSQL_CAPABILITIES, session_settings: ['busy_timeout', 'foreign_keys'] },
}

/**
 * Text of the form of a new SQLite connection, once the engines are read.
 */
async function formText(): Promise<string> {
  const wrapper = mount(ConnectionFormFiles, { props: { form: emptyForm('sqlite') } })
  await flushPromises()
  return wrapper.text()
}

describe('ConnectionFormFiles', () => {
  it('states beside the queries run on connection the pragmas they may change', async () => {
    api.fetchEngines.mockResolvedValue([SQLITE])
    expect(await formText()).toContain('Seuls ceux-ci sont permis : busy_timeout, foreign_keys.')
  })

  it('names no pragma while the engines are unknown', async () => {
    api.fetchEngines.mockRejectedValue(new Error('unreachable'))
    const text = await formText()
    expect(text).toContain('Pragmas exécutés à l’ouverture de chaque connexion')
    expect(text).not.toContain('permis')
  })

  it('adds, changes and removes the allowed folders', async () => {
    api.fetchEngines.mockResolvedValue([SQLITE])
    // Reactive, as the input of the manager.
    const form = reactive(emptyForm('sqlite'))
    const wrapper = mount(ConnectionFormFiles, { props: { form } })
    await flushPromises()
    expect(wrapper.text()).toContain('Aucun dossier : les requêtes n’atteignent que les bases')
    expect(wrapper.text()).toContain('Les tables CSV (CREATE VIRTUAL TABLE … USING csv)')

    const button = () => wrapper.findAll('button').find((b) => b.text() === 'Ajouter un dossier')
    await button()!.trigger('click')
    const field = wrapper.get('input[aria-label="Dossier autorisé 1"]')
    await field.setValue('D:/data/imports')
    expect(form.allowed_folders).toEqual(['D:/data/imports'])

    await wrapper.get('button[aria-label="Retirer le dossier autorisé 1"]').trigger('click')
    expect(form.allowed_folders).toEqual([])
  })

  it('warns when the statements reach every file', async () => {
    api.fetchEngines.mockResolvedValue([SQLITE])
    const form: ConnectionForm = { ...emptyForm('duckdb'), allowed_folders_only: false }
    const wrapper = mount(ConnectionFormFiles, { props: { form } })
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain(
      'Les requêtes atteignent tout fichier que le serveur de Prisme peut lire.',
    )
    expect(text).toContain('read_csv, read_parquet, COPY … TO, ATTACH')
    expect(wrapper.findAll('button').some((b) => b.text() === 'Ajouter un dossier')).toBe(false)
  })
})
