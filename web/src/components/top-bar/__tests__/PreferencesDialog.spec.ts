import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { Settings } from '@/api/generated/Settings'
import type { SettingsUpdate } from '@/api/generated/SettingsUpdate'
import type { UpdateSettings } from '@/api/generated/UpdateSettings'
import { useUpdateStore } from '@/stores/update'

import PreferencesDialog from '../PreferencesDialog.vue'

/**
 * Settings saved on the server: read-only sessions, `DELETE` allowed.
 */
const SAVED: Settings = {
  row_limit: 1000,
  row_limit_choices: [1000, 2000],
  read_only_session: true,
  allowed_writes: ['delete'],
  history_retention_days: 30,
  debug_retention_days: 30,
  closed_editors_retention_days: 1,
  qualified_names: ['drop_table', 'truncate_table'],
  indent_size: 4,
  editor_save_ms: 1000,
  editor_max_megabytes: 10,
  concat_max_bytes: 1000,
  pivot_refresh_ms: 1000,
  remote_connect_timeout_seconds: 10,
  remote_download_timeout_minutes: 5,
  remote_max_megabytes: 1000,
  remote_cache_days: 30,
  time_zone: '',
  zoned_text: 'session',
  language: '',
  notebook_sql_lines: 10,
  notebook_result_rows: 8,
  notebook_width_percent: 100,
  notebook_link_levels: 10,
  notebook_link_gap: 3,
  charts: { values: {}, palettes: [] },
}

const settingsApi = vi.hoisted(() => ({
  getSettings: vi.fn<() => Promise<Settings>>(),
  updateSettings: vi.fn<(update: SettingsUpdate) => Promise<Settings>>(),
}))
vi.mock('@/api/settings', () => settingsApi)

/**
 * Settings of the update saved on the server.
 */
const UPDATE_SAVED: UpdateSettings = {
  check: true,
  mode: 'offer',
  ignored_version: '0.21.0',
  seen_version: '0.20.0',
}

const updateApi = vi.hoisted(() => ({
  getUpdateSettings: vi.fn<() => Promise<UpdateSettings>>(),
  putUpdateSettings: vi.fn<(settings: UpdateSettings) => Promise<UpdateSettings>>(),
  getUpdate: vi.fn<() => Promise<never>>(),
  getVersions: vi.fn<() => Promise<never[]>>(async () => []),
}))
vi.mock('@/api/update', () => updateApi)

/**
 * Opens the window on the saved values, with the given settings.
 *
 * @param settings Settings saved on the server.
 */
async function openWindow(settings: Settings = SAVED): Promise<void> {
  settingsApi.getSettings.mockResolvedValue({ ...settings })
  const wrapper = mount(PreferencesDialog, { props: { open: false }, attachTo: document.body })
  await wrapper.setProps({ open: true })
  await flushPromises()
}

/**
 * Shows a section of the window, by the name of its tab.
 *
 * @param name Name of the section ("Requêtes"...).
 */
async function showSection(name: string): Promise<void> {
  const tab = [...document.querySelectorAll<HTMLElement>('[role="tab"]')].find(
    (element) => element.textContent?.trim() === name,
  )
  if (tab === undefined) {
    throw new Error(`no section ${name}`)
  }
  tab.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0 }))
  await flushPromises()
}

/**
 * Element of the window found by a selector.
 *
 * @param selector CSS selector of the element.
 */
function find<T extends Element>(selector: string): T {
  const element = document.querySelector<T>(selector)
  if (element === null) {
    throw new Error(`nothing matches ${selector}`)
  }
  return element
}

/**
 * Checkbox of a kind of write, found by its statement.
 *
 * @param statement Statement of the kind (`INSERT`, `CREATE TABLE`...).
 */
function writeBox(statement: string): HTMLInputElement {
  return find<HTMLInputElement>(`input[aria-label="${statement}"]`)
}

/**
 * Types a value in a field, as the keyboard would.
 *
 * @param field Field typed in.
 * @param value Value typed.
 */
function type(field: HTMLInputElement, value: string): void {
  field.value = value
  field.dispatchEvent(new Event('input'))
}

/**
 * Submits the window, as its "Enregistrer" button does.
 */
async function submit(): Promise<void> {
  find<HTMLFormElement>('#preferences-form').requestSubmit()
  await flushPromises()
}

beforeEach(() => {
  setActivePinia(createPinia())
  document.body.innerHTML = ''
  vi.clearAllMocks()
  settingsApi.updateSettings.mockImplementation(async (update) => ({ ...SAVED, ...update }))
  updateApi.getUpdateSettings.mockResolvedValue({ ...UPDATE_SAVED })
  updateApi.putUpdateSettings.mockImplementation(async (settings) => ({ ...settings }))
  updateApi.getUpdate.mockRejectedValue(new Error('not read'))
})

describe('updates', () => {
  it('shows the saved settings, then saves those chosen with the rest of the window', async () => {
    await openWindow()
    await showSection('Updates')

    expect(find('#preferences-update-check').getAttribute('aria-checked')).toBe('true')
    expect(document.body.textContent).toContain('Version 0.21.0 is ignored')

    find<HTMLElement>('#preferences-update-check').click()
    await flushPromises()
    const reset = [...document.querySelectorAll('button')].find(
      (button) => button.textContent?.trim() === 'Stop ignoring',
    )
    reset?.click()
    await flushPromises()
    await submit()

    expect(updateApi.putUpdateSettings).toHaveBeenCalledWith({
      check: false,
      mode: 'offer',
      ignored_version: '',
      seen_version: '0.20.0',
    })
  })

  it('opens on the history of the versions when it is asked for', async () => {
    useUpdateStore().versionsRequested = true
    await openWindow()

    expect(document.body.textContent).toContain('The version installed and the history')
    expect(useUpdateStore().versionsRequested).toBe(false)
  })
})

describe('database name required', () => {
  /**
   * Checkbox of the guard of a statement, found by its statement.
   *
   * @param statement Statement of the kind (`DROP TABLE`...).
   */
  function guardBox(statement: string): HTMLInputElement {
    return find<HTMLInputElement>(`input[aria-label="Database name required for ${statement}"]`)
  }

  it('shows the guards on, then saves those chosen', async () => {
    await openWindow()
    await showSection('Protections')

    expect(guardBox('DROP TABLE').checked).toBe(true)
    expect(guardBox('TRUNCATE TABLE').checked).toBe(true)
    expect(guardBox('DROP VIEW').checked).toBe(false)

    guardBox('DROP TABLE').click()
    await flushPromises()
    guardBox('DROP VIEW').click()
    await flushPromises()
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ qualified_names: ['truncate_table', 'drop_view'] }),
    )
  })
})

describe('language', () => {
  /**
   * Text of the language select, once the language of the window (loaded on demand) is shown.
   *
   * @param expected Text expected.
   */
  async function selectShows(expected: string): Promise<HTMLElement> {
    const select = find<HTMLElement>('#preferences-language')
    await vi.waitFor(() => expect(select.textContent?.trim()).toBe(expected), 5000)
    return select
  }

  beforeEach(() => {
    vi.spyOn(navigator, 'languages', 'get').mockReturnValue(['fr-FR'])
  })

  it('shows the automatic choice by default, then saves it as no language', async () => {
    await openWindow()
    await selectShows('Automatique')

    await submit()
    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ language: '' }),
    )
  })

  it('shows the saved language with its name and its flag, and saves its code', async () => {
    await openWindow({ ...SAVED, language: 'de' })
    const select = await selectShows('Deutsch')
    expect(select.querySelector('img')?.getAttribute('src')).toContain('svg')

    await submit()
    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ language: 'de' }),
    )
  })

  it('shows the automatic choice for a language that Prisme does not have', async () => {
    await openWindow({ ...SAVED, language: 'xx' })
    const select = await selectShows('Automatique')
    expect(select.querySelector('img')).toBeNull()
  })
})

describe('writes', () => {
  it('greys the writes out while the sessions are read-only, then saves those chosen', async () => {
    await openWindow()
    await showSection('Protections')

    expect(writeBox('DELETE').checked).toBe(true)
    expect(writeBox('INSERT').matches(':disabled')).toBe(true)
    // A read-only session still attaches a database, read-only too.
    expect(writeBox('ATTACH / DETACH').matches(':disabled')).toBe(false)

    find<HTMLButtonElement>('#preferences-read-only').click()
    await flushPromises()
    expect(writeBox('INSERT').matches(':disabled')).toBe(false)
    // One allowed out of every kind of the server (`WriteKind::ALL`).
    expect(document.body.textContent).toContain('1 sur 50.')

    writeBox('CREATE TABLE').click()
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({
        read_only_session: false,
        allowed_writes: ['delete', 'create_table'],
      }),
    )
  })

  it('keeps each verb in its column, an object without the verb leaving its cell empty', async () => {
    await openWindow()
    await showSection('Protections')

    const column = (statement: string): string | undefined =>
      [...(writeBox(statement).parentElement?.classList ?? [])].find((name) =>
        name.startsWith('col-start-'),
      )
    expect(column('DROP VIEW')).toBe(column('DROP TABLE'))
    expect(column('DROP EVENT')).toBe(column('DROP TABLE'))
    expect(column('ALTER EVENT')).toBe(column('ALTER TABLE'))
    expect(column('TRUNCATE TABLE')).toBe(column('DROP TABLE'))
  })
})

describe('longest text of a GROUP_CONCAT', () => {
  it('shows the saved length, then saves the one typed', async () => {
    await openWindow({ ...SAVED, concat_max_bytes: 2000 })
    await showSection('Pivoteur')

    const field = find<HTMLInputElement>('#preferences-concat')
    expect(field.value).toBe('2000')
    expect([field.min, field.max]).toEqual(['100', '1000000'])

    type(field, '4000')
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ concat_max_bytes: 4000 }),
    )
  })
})

describe('delay before the save of the text of an editor', () => {
  it('shows the saved delay in seconds, then saves the one typed in milliseconds', async () => {
    await openWindow({ ...SAVED, editor_save_ms: 2500 })
    await showSection('Éditeur SQL')

    const field = find<HTMLInputElement>('#preferences-save')
    expect(field.value).toBe('2.5')
    expect([field.min, field.max, field.step]).toEqual(['0.1', '10', '0.1'])

    type(field, '0.4')
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ editor_save_ms: 400 }),
    )
  })
})

describe('largest text of an editor', () => {
  it('shows the saved size, its bounds, then saves the one typed', async () => {
    await openWindow({ ...SAVED, editor_max_megabytes: 20 })
    await showSection('Éditeur SQL')

    const field = find<HTMLInputElement>('#preferences-editor-size')
    expect(field.value).toBe('20')
    expect([field.min, field.max]).toEqual(['1', '50'])

    type(field, '50')
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ editor_max_megabytes: 50 }),
    )
  })
})

describe('sizes of the notebooks', () => {
  it('shows the saved sizes, their bounds, then saves the ones typed', async () => {
    await openWindow({ ...SAVED, notebook_sql_lines: 20 })
    await showSection('Carnets')

    const lines = find<HTMLInputElement>('#preferences-notebook-sql')
    const rows = find<HTMLInputElement>('#preferences-notebook-result')
    const width = find<HTMLInputElement>('#preferences-notebook-width')
    expect([lines.value, rows.value, width.value]).toEqual(['20', '8', '100'])
    expect([lines, rows, width].map((field) => [field.min, field.max])).toEqual([
      ['4', '50'],
      ['3', '50'],
      ['50', '100'],
    ])

    type(rows, '12')
    type(width, '70')
    type(find<HTMLInputElement>('#preferences-notebook-link-levels'), '6')
    type(find<HTMLInputElement>('#preferences-notebook-link-gap'), '4')
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({
        notebook_sql_lines: 20,
        notebook_result_rows: 12,
        notebook_width_percent: 70,
        notebook_link_levels: 6,
        notebook_link_gap: 4,
      }),
    )
  })
})

describe('delay between two computations of the Pivoteur', () => {
  it('shows the saved delay in seconds, then saves the one typed in milliseconds', async () => {
    await openWindow({ ...SAVED, pivot_refresh_ms: 2500 })
    await showSection('Pivoteur')

    const field = find<HTMLInputElement>('#preferences-refresh')
    expect(field.value).toBe('2.5')
    expect([field.min, field.max, field.step]).toEqual(['0.2', '60', '0.1'])

    type(field, '0.3')
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ pivot_refresh_ms: 300 }),
    )
  })
})

describe('reading of the remote databases', () => {
  it('shows the saved time zone and offers the known ones, then saves the one typed', async () => {
    await openWindow({ ...SAVED, time_zone: 'Europe/Paris', zoned_text: 'utc' })
    await showSection('Requêtes')

    const zone = find<HTMLInputElement>('#preferences-time-zone')
    expect(zone.value).toBe('Europe/Paris')
    const offered = [...document.querySelectorAll('#preferences-time-zones option')].map(
      (option) => (option as HTMLOptionElement).value,
    )
    expect(offered).toContain('America/New_York')

    type(zone, '  America/New_York ')
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({ time_zone: 'America/New_York', zoned_text: 'utc' }),
    )
  })

  it('shows the saved limits, then saves those typed', async () => {
    await openWindow({ ...SAVED, remote_max_megabytes: 2000 })
    await showSection('Bases distantes')

    const size = find<HTMLInputElement>('#preferences-remote-size')
    expect(size.value).toBe('2000')
    expect([size.min, size.max]).toEqual(['1', '100000'])
    expect(find<HTMLInputElement>('#preferences-remote-connect').value).toBe('10')

    type(size, '500')
    type(find<HTMLInputElement>('#preferences-remote-cache'), '7')
    await submit()

    expect(settingsApi.updateSettings).toHaveBeenCalledWith(
      expect.objectContaining({
        remote_connect_timeout_seconds: 10,
        remote_download_timeout_minutes: 5,
        remote_max_megabytes: 500,
        remote_cache_days: 7,
      }),
    )
  })
})
