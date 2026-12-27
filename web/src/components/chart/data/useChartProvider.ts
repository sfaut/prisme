/**
 * Figures of the chart of a result: the engine of the Pivoteur holds its rows in a Worker, and the
 * chart follows them during the reception, at the pace set for the Pivoteur: a drawing starts once
 * the previous one has ended, at most once per delay, and a last one ends the reception.
 */

import type { DataProvider } from 'abscisse'
import { computed, onScopeDispose, type ShallowRef, shallowRef, toRaw, watch } from 'vue'

import { failed, shownResult } from '@/api/querySession/selectors'
import type { Cell, QueryResult, QueryTab, UserFilter } from '@/api/querySession/state'
import { DEFAULT_REFRESH_MS, PivotClient } from '@/components/pivot/pivotClient'
import { rowTest } from '@/components/result/resultGrid'
import { useSettingsStore } from '@/stores/settings'

import { pivotProvider } from '../pivotProvider'
import type { Field } from './fields'

/**
 * Follows the rows of a result for its chart.
 *
 * @param tab Result tab.
 * @param active Is the chart on screen? The Worker stops when it is not.
 * @param fields Columns of the result, by the names the chart uses.
 * @param filter Filter of the rows drawn, `null` to draw them all.
 * @returns The provider of the rows received so far, replaced each time the chart is to be drawn
 *     again; `null` before the first rows.
 */
export function useChartProvider(
  tab: () => QueryTab,
  active: () => boolean,
  fields: () => Field[],
  filter: () => UserFilter | null,
): Readonly<ShallowRef<DataProvider | null>> {
  const settings = useSettingsStore()
  const provider = shallowRef<DataProvider | null>(null)

  const result = computed(() => shownResult(tab()))
  const receiving = computed(() => tab().result === result.value && !tab().done)
  const source = computed(() =>
    active() && !failed(tab()) && (result.value?.columns.length ?? 0) > 0 ? result.value : null,
  )

  let client: PivotClient | null = null
  let held: QueryResult | null = null
  let timer: ReturnType<typeof setTimeout> | null = null
  let lastStart = -Infinity
  let asked = false
  let reading: DataProvider | null = null

  /**
   * Test that a row drawn passes, `null` to draw them all.
   */
  function kept(): ((row: Cell[]) => boolean) | null {
    const asked = filter()
    return asked === null ? null : rowTest(asked)
  }

  /**
   * Stops the Worker. The last drawing stays: a chart that comes back shows it at once.
   */
  function close(): void {
    if (timer !== null) clearTimeout(timer)
    timer = null
    asked = false
    reading = null
    client?.close()
    client = null
    held = null
  }

  onScopeDispose(close)

  /**
   * Gives the chart the rows copied so far.
   */
  function refresh(): void {
    const own = client
    const shown = held
    if (own === null || shown === null) {
      return
    }
    asked = false
    lastStart = performance.now()
    const raw = toRaw(shown.rows)
    const test = kept()
    let rows: Cell[][] | null = null
    const base = pivotProvider({
      names: fields().map(({ name }) => name),
      types: shown.columnTypes,
      rows: () => (test === null ? raw : (rows ??= raw.filter(test))),
      raw: () => raw,
      engine: own,
    })
    const next: DataProvider = {
      capabilities: base.capabilities,
      async read(query, signal) {
        reading = next
        try {
          return await base.read(query, signal)
        } catch (error) {
          // The Worker stopped by the page is no error of the chart: another reading comes.
          return client === own ? Promise.reject(error) : await new Promise<never>(() => {})
        } finally {
          if (reading === next) {
            reading = null
            plan()
          }
        }
      },
    }
    provider.value = next
  }

  /**
   * Plans the drawing that the rows received since ask for.
   */
  function plan(): void {
    if (!asked || timer !== null || reading !== null) {
      return
    }
    const delay = settings.settings?.pivot_refresh_ms ?? DEFAULT_REFRESH_MS
    timer = setTimeout(
      () => {
        timer = null
        if (asked && reading === null) refresh()
      },
      Math.max(0, lastStart + delay - performance.now()),
    )
  }

  /**
   * Starts the Worker of a result, and gives its first rows to the chart.
   *
   * @param shown Result, `null` for none.
   */
  function start(shown: QueryResult | null): void {
    close()
    if (shown === null) {
      return
    }
    client = PivotClient.start(shown)
    held = shown
    client.setKept(kept())
    if (receiving.value) {
      if (shown.rowCount > 0) refresh()
    } else {
      // A refusal of the copy comes back with the reading.
      client.end().catch(() => {})
      refresh()
    }
  }

  watch(source, start, { immediate: true })

  watch(filter, () => {
    client?.setKept(kept())
    refresh()
  })

  watch(
    () => result.value?.rowCount,
    () => {
      if (client !== null && held === result.value && receiving.value) {
        client.follow()
        asked = true
        plan()
      }
    },
  )

  watch(receiving, (now, before) => {
    if (before && !now && client !== null && held === result.value) {
      client.end().catch(() => {})
      refresh()
    }
  })

  return provider
}
