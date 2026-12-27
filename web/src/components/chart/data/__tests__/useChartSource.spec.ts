import { flushPromises } from '@vue/test-utils'
import type { DataSource } from 'abscisse'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick, reactive, ref, type ShallowRef } from 'vue'

import type { QueryTab } from '@/api/querySession/state'
import { finishedTab } from '@/components/result/__tests__/resultTabs'

import { useChartSource } from '../useChartSource'

/**
 * Engine of the tests, which keeps what is asked of it.
 */
const engine = vi.hoisted(() => ({
  follow: vi.fn<() => void>(),
  end: vi.fn<() => Promise<void>>(async () => {}),
  setKept: vi.fn<(test: unknown) => void>(),
  close: vi.fn<() => void>(),
  start: vi.fn<(result: unknown) => unknown>(),
}))

/**
 * Readings under way, ended by the tests.
 */
const readings = vi.hoisted(() => [] as { resolve: () => void; reject: (why: Error) => void }[])

vi.mock('@/components/pivot/pivotClient', () => ({
  DEFAULT_REFRESH_MS: 200,
  PivotClient: { start: engine.start },
}))
vi.mock('../../pivotSource', async (original) => ({
  ...(await original<object>()),
  pivotSource: () => ({
    capabilities: { computes: [], groupings: [] },
    read: () =>
      new Promise((resolve, reject) => {
        readings.push({ resolve: () => resolve({ columns: [] }), reject })
      }),
  }),
}))

const scope = { current: effectScope() }

beforeEach(() => {
  vi.useFakeTimers()
  setActivePinia(createPinia())
  readings.length = 0
  vi.clearAllMocks()
  engine.start.mockReturnValue(engine)
  scope.current = effectScope()
})
afterEach(() => {
  scope.current.stop()
  vi.useRealTimers()
})

/**
 * Follows a tab, and reads each source as the chart does.
 *
 * @param tab Tab.
 */
function follow(tab: QueryTab) {
  const active = ref(true)
  const source = scope.current.run(() =>
    useChartSource(
      () => tab,
      () => active.value,
      () => [{ name: 'a', family: 'integer' }],
      () => tab.filter,
    ),
  ) as Readonly<ShallowRef<DataSource | null>>
  const read = () => source.value!.read({ groups: [], measures: [] }, new AbortController().signal)
  return { active, source, read }
}

/**
 * Tab whose rows are being received.
 */
function receivingTab(): QueryTab {
  const tab = reactive(finishedTab(['a'], [['1']]))
  tab.done = false
  return tab
}

/**
 * Receives a row.
 *
 * @param tab Tab.
 */
async function receive(tab: QueryTab): Promise<void> {
  tab.result!.rows.push(['2'])
  tab.result!.rowCount++
  await nextTick()
}

describe('useChartSource', () => {
  it('reads a finished result once, all its rows given', () => {
    const { source } = follow(reactive(finishedTab(['a'], [['1']])))
    expect(engine.end).toHaveBeenCalledOnce()
    expect(source.value).not.toBeNull()
  })

  it('draws again during the reception, once the drawing under way has ended', async () => {
    const tab = receivingTab()
    const { source, read } = follow(tab)
    const first = source.value
    const drawing = read()
    await receive(tab)
    await vi.advanceTimersByTimeAsync(1000)
    expect(engine.follow).toHaveBeenCalled()
    expect(source.value).toBe(first)

    readings[0]!.resolve()
    await drawing
    await vi.advanceTimersByTimeAsync(0)
    expect(source.value).not.toBe(first)
  })

  it('waits for the delay between two drawings, and ends with a last one', async () => {
    const tab = receivingTab()
    const { source } = follow(tab)
    const first = source.value
    await receive(tab)
    await vi.advanceTimersByTimeAsync(150)
    expect(source.value).toBe(first)
    await vi.advanceTimersByTimeAsync(60)
    const second = source.value
    expect(second).not.toBe(first)

    tab.done = true
    await nextTick()
    expect(engine.end).toHaveBeenCalledOnce()
    expect(source.value).not.toBe(second)
  })

  it('stops the engine of a chart off the screen, whose reading ends in silence', async () => {
    const { active, read } = follow(reactive(finishedTab(['a'], [['1']])))
    const settled = vi.fn<() => void>()
    read().then(settled, settled)
    active.value = false
    await nextTick()
    expect(engine.close).toHaveBeenCalledOnce()
    readings[0]!.reject(new Error('closed'))
    await flushPromises()
    expect(settled).not.toHaveBeenCalled()
  })

  it('draws the rows that the filter keeps', async () => {
    const tab = reactive(finishedTab(['a'], [['1']]))
    const { source } = follow(tab)
    const first = source.value
    tab.filter = { ...tab.filter, text: '1' }
    await nextTick()
    expect(engine.setKept).toHaveBeenLastCalledWith(expect.any(Function))
    expect(source.value).not.toBe(first)
  })
})
