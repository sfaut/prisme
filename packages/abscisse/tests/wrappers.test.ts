/**
 * One suite for the three ways to draw a chart: the core, the Vue component and the HTML element.
 * They hold the same contract, or the wrapper is wrong.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type App, createApp, h, reactive, ref, shallowReactive } from 'vue'

import type { AbscisseChartElement } from '../src/element'
import '../src/element'
import {
  type ChartData,
  type ChartInput,
  type ChartState,
  type Columns,
  createChart,
  type DataSource,
  dataSource,
  type Picked,
} from '../src/index'
import { AbscisseChart } from '../src/vue'
import { freeze, sales, settled } from './helpers'

/**
 * A chart in a page, whatever draws it.
 */
interface Mounted {
  update(change: Partial<ChartInput>): void
  toSvg(size: { width: number; height: number }): string
  destroy(): void
}

type Mount = (
  host: HTMLElement,
  input: ChartInput,
  told: { pick: (picked: Picked) => void; state: (state: ChartState) => void },
) => Mounted

const mountCore: Mount = (host, input, told) => {
  const chart = createChart(host, input)
  chart.on('pick', told.pick)
  chart.on('state', told.state)
  return chart
}

const mountVue: Mount = (host, input, told) => {
  const props = shallowReactive({ ...input })
  const chart = ref<{ toSvg: Mounted['toSvg'] }>()
  const app = createApp(() =>
    h(AbscisseChart, { ...props, ref: chart, onPick: told.pick, onState: told.state }),
  )
  app.mount(host)
  return {
    update: (change) => void Object.assign(props, change),
    toSvg: (size) => chart.value?.toSvg(size) ?? '',
    destroy: () => app.unmount(),
  }
}

const mountElement: Mount = (host, input, told) => {
  const element = document.createElement('abscisse-chart')
  Object.assign(element, input)
  const listen = <Detail>(name: string, listener: (detail: Detail) => void) =>
    element.addEventListener(name, (event) => listener((event as CustomEvent<Detail>).detail))
  listen('abscisse-pick', told.pick)
  listen('abscisse-state', told.state)
  host.append(element)
  return {
    update: (change) => void Object.assign(element, change),
    toSvg: (size) => element.toSvg(size),
    destroy: () => element.remove(),
  }
}

const INPUT: ChartInput = freeze({
  spec: {
    kind: 'line',
    x: { field: 'sold_at', period: 'month' },
    y: [{ field: 'amount', compute: 'sum' }],
    series: { field: 'country' },
  },
  data: sales,
  options: { size: { width: 400, height: 200 } },
})

/**
 * The same figures, in columns.
 */
const columns: Columns = Object.fromEntries(
  Object.keys(sales[0] as object).map((field) => [field, sales.map((row) => row[field] ?? null)]),
)

/**
 * Drawing of a chart, without the number that names it in its page.
 *
 * @param host Element that holds it.
 */
const drawing = (host: Element) =>
  (host.querySelector('svg')?.outerHTML ?? '').replace(/abscisse-\d+/g, 'abscisse')

/**
 * Drawing of the core from the rows.
 */
async function expected(): Promise<string> {
  const host = document.createElement('div')
  const chart = createChart(host, INPUT)
  await settled()
  await settled()
  const drawn = drawing(host)
  chart.destroy()
  return drawn
}

describe.each([
  ['core', mountCore],
  ['Vue component', mountVue],
  ['HTML element', mountElement],
] as [string, Mount][])('%s', (_, mount) => {
  let host: HTMLElement
  let states: string[]
  let last: ChartState | undefined
  let picked: Picked[]
  let mounted: Mounted

  const start = async (change: Partial<ChartInput> = {}) => {
    mounted = mount(
      host,
      { ...INPUT, ...change },
      {
        pick: (one) => picked.push(one),
        state: (one) => {
          states.push(one.state)
          last = one
        },
      },
    )
    await settled()
    await settled()
  }

  beforeEach(() => {
    host = document.createElement('div')
    document.body.append(host)
    states = []
    last = undefined
    picked = []
  })
  afterEach(() => {
    mounted.destroy()
    host.remove()
    vi.useRealTimers()
  })

  it('draws, and tells its states', async () => {
    await start()
    expect(states).toEqual(['waiting', 'drawn'])
    expect(host.querySelectorAll('path')).toHaveLength(2)
    expect(host.querySelector('svg')?.textContent).toContain('01022026')
  })

  it.each([
    ['rows', sales],
    ['columns', columns],
    ['a source', dataSource(sales)],
  ])('draws the same chart from %s', async (_name, data) => {
    await start({ data })
    expect(last?.state).toBe('drawn')
    expect(drawing(host)).toBe(await expected())
  })

  it('says what is expected without data, and what is wrong with them', async () => {
    await start({ data: undefined as never })
    expect(host.textContent).toBe(
      'data is missing: give rows, columns, or a source that reads them',
    )
    mounted.update({ data: 'sales' as never })
    await settled()
    await settled()
    expect(host.textContent).toContain('sales')
    mounted.update({ data: sales })
    await settled()
    await settled()
    expect(last?.state).toBe('drawn')
  })

  it('reads with the keyboard, and says it to a screen reader', async () => {
    await start()
    const svg = host.querySelector('svg') as SVGSVGElement
    const said = () => svg.getAttribute('aria-valuetext')
    const press = (key: string) =>
      svg.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
    const tooltip = () => host.querySelector('.abscisse-tooltip')
    expect(svg.getAttribute('role')).toBe('slider')
    expect(svg.getAttribute('aria-label')).toBe(
      'Lines of France, Belgique, from 2026-01 to 2026-02',
    )
    expect(said()).toBe('2026-01: France 160, Belgique 105')
    expect(tooltip()).toBeNull()
    press('ArrowRight')
    expect(said()).toBe('2026-01: France 160, Belgique 105')
    press('ArrowRight')
    expect(said()).toBe('2026-02: France 145, Belgique 90')
    expect(svg.getAttribute('aria-valuenow')).toBe('2')
    expect(tooltip()?.textContent).toBe('2026-02France145Belgique90')
    press('ArrowDown')
    press('Enter')
    expect(picked).toEqual([{ x: '2026-02', series: 'France' }])
    press('Escape')
    expect(tooltip()).toBeNull()
  })

  it('follows the pointer, and leaves with it', async () => {
    await start()
    const root = host.querySelector('.abscisse') as HTMLElement
    const move = (type: string, clientX: number, clientY: number) =>
      root.dispatchEvent(new MouseEvent(type, { clientX, clientY, bubbles: true }))
    move('pointermove', 60, 60)
    expect(host.querySelector('.abscisse-tooltip')?.textContent).toContain('2026-01')
    expect(host.querySelectorAll('circle')).toHaveLength(2)
    move('pointerleave', 0, 0)
    expect(host.querySelector('.abscisse-tooltip')).toBeNull()
    expect(host.querySelectorAll('circle')).toHaveLength(0)
  })

  it('is a plain picture when it is not interactive', async () => {
    await start({ options: { ...INPUT.options, interactive: false } })
    const svg = host.querySelector('svg')
    expect([svg?.getAttribute('role'), svg?.hasAttribute('tabindex')]).toEqual(['img', false])
    const root = host.querySelector('.abscisse') as HTMLElement
    root.dispatchEvent(new MouseEvent('pointermove', { clientX: 60, clientY: 60, bubbles: true }))
    expect(host.querySelector('.abscisse-tooltip')).toBeNull()
    expect(mounted.toSvg({ width: 300, height: 200 })).toContain('role="img"')
  })

  it('draws again with other settings, without reading again', async () => {
    const data = dataSource(sales)
    const read = vi.spyOn(data, 'read')
    await start({ data })
    mounted.update({ options: { ...INPUT.options, line: { width: 7 } } })
    mounted.update({ spec: { ...INPUT.spec, seriesOrder: ['Belgique'] } })
    mounted.update({ format: (value, _field, place) => `${place} ${value}` })
    await settled()
    await settled()
    expect(read).toHaveBeenCalledTimes(1)
    expect(host.querySelector('path')?.getAttribute('stroke-width')).toBe('7')
    expect(host.textContent).toContain('tick 2026-01')
  })

  it('reads again when the question changes, and gives up the last answer', async () => {
    const signals: AbortSignal[] = []
    const answers: (() => void)[] = []
    const source = dataSource(sales)
    const data: DataSource = {
      capabilities: source.capabilities,
      async read(query, signal) {
        signals.push(signal)
        const table = await source.read(query, signal)
        await new Promise<void>((resolve) => answers.push(resolve))
        return table
      },
    }
    await start({ data })
    mounted.update({ spec: { ...INPUT.spec, x: { field: 'shelf' } } })
    await settled()
    await settled()
    expect(signals.map(({ aborted }) => aborted)).toEqual([true, false])
    answers[1]?.()
    await settled()
    answers[0]?.()
    await settled()
    expect(host.textContent).toContain('Livres')
    expect(host.textContent).not.toContain('2026-01')
  })

  it('shows an error in place of the chart, then the chart once it is right', async () => {
    await start({ options: { line: { width: -1 } } })
    expect(host.querySelector('svg')).toBeNull()
    expect((host.querySelector('.abscisse') as HTMLElement).style.height).toBe('100%')
    expect(host.textContent).toBe('options.line.width is -1: give a number of 0 or more')
    expect(last).toMatchObject({ state: 'error', message: { code: 'setting-type' } })
    mounted.update({ options: INPUT.options })
    await settled()
    await settled()
    expect(host.querySelector('svg')).not.toBeNull()
    expect(states.at(-1)).toBe('drawn')
  })

  it('shows why a source failed, in the language of the application', async () => {
    const data: DataSource = {
      capabilities: dataSource([]).capabilities,
      read: () => Promise.reject(new Error('connection lost')),
    }
    await start({
      data,
      describe: ({ code, values }) =>
        code === 'read-failed' ? `Lecture impossible : ${values.reason}` : undefined,
    })
    expect(host.textContent).toBe('Lecture impossible : connection lost')
  })

  it('refuses an answer that is not the table asked', async () => {
    const data: DataSource = {
      capabilities: dataSource([]).capabilities,
      read: async () => ({ columns: [] }),
    }
    await start({ data })
    expect(host.textContent).toBe('the source answered with 0 columns, 3 asked')
  })

  it('refuses bins that do not follow the rows', async () => {
    const { read, capabilities } = dataSource(sales)
    await start({
      data: {
        capabilities,
        read: async (query, signal) => ({ ...(await read(query, signal)), bins: [] }),
      },
    })
    expect(host.textContent).toContain('bins:')
  })

  it('says that there is nothing to draw', async () => {
    await start({ data: [] })
    expect(states).toEqual(['waiting', 'empty'])
    expect(host.textContent).toBe('Nothing to draw')
  })

  it('says that it waits, after a moment', async () => {
    const data: DataSource = {
      capabilities: dataSource([]).capabilities,
      read: () => new Promise(() => {}),
    }
    await start({ data })
    expect(host.textContent).toBe('')
    await new Promise((resolve) => setTimeout(resolve, 320))
    expect(host.textContent).toBe('Reading the figures…')
    expect(host.querySelector('[aria-busy]')).not.toBeNull()
  })

  it('writes under the drawing what the source left out', async () => {
    const data = dataSource([...sales, { sold_at: null, amount: 1, country: 'France' }])
    await start({ data })
    expect(host.querySelector('svg')?.textContent).toContain('Rows left out for want of a date: 1')
    expect(mounted.toSvg({ width: 300, height: 200 })).toContain('for want of a date')
  })

  it('tells the point that is clicked', async () => {
    await start()
    const root = host.querySelector('.abscisse') as HTMLElement
    const click = (clientX: number, clientY: number) =>
      root.dispatchEvent(new MouseEvent('click', { clientX, clientY, bubbles: true }))
    const d = host.querySelector('path')?.getAttribute('d') ?? ''
    const [, x, y] = /^M([\d.]+),([\d.]+)/.exec(d) ?? []
    click(Number(x) + 3, Number(y) - 3)
    expect(picked).toEqual([{ x: '2026-01', series: 'France' }])
    click(200, 199)
    mounted.update({ options: { ...INPUT.options, interactive: false } })
    await settled()
    click(Number(x), Number(y))
    expect(picked).toHaveLength(1)
  })

  it('opens a slice of a pie, tells it, and goes back', async () => {
    const spec: ChartInput['spec'] = {
      kind: 'pie',
      x: { field: 'country' },
      levels: [{ field: 'shelf' }],
      y: [{ field: 'amount', compute: 'sum' }],
    }
    await start({ spec })
    const said = () => host.querySelector('svg')?.getAttribute('aria-label')
    const press = (key: string) =>
      host
        .querySelector('svg')
        ?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
    const whole = 'Pie of sum(amount): France 61%, Belgique 39%'
    expect(said()).toBe(whole)
    host
      .querySelector('.abscisse')
      ?.dispatchEvent(new MouseEvent('click', { clientX: 215, clientY: 110, bubbles: true }))
    expect(said()).toBe('Pie of sum(amount): Livres 57.4%, Jeux 42.6%')
    expect(mounted.toSvg({ width: 400, height: 300 })).toContain('‹ France')
    press('End')
    press('Enter')
    expect(picked).toEqual([{ x: 'France' }, { x: 'France', levels: ['Jeux'] }])
    // Settings change, the slice stays open; another question starts from the whole pie.
    mounted.update({ options: { ...INPUT.options, pie: { hole: 0.4 } } })
    await settled()
    expect(said()).toContain('Livres')
    press('Home')
    press('ArrowUp')
    press('Enter')
    expect(said()).toBe(whole)
    press('Home')
    press('Enter')
    mounted.update({ spec: { ...spec, levels: [] } })
    await settled()
    await settled()
    expect(said()).toBe(whole)
    expect(states.at(-1)).toBe('drawn')
  })

  it('says that a pie of zeros has nothing to draw', async () => {
    const data = dataSource([{ country: 'France', amount: 0 }])
    await start({ data, spec: { kind: 'pie', x: { field: 'country' }, y: INPUT.spec.y } })
    expect(host.textContent).toBe('Nothing to draw')
  })

  it('gives the drawing as a text, at a size of its own', async () => {
    await start()
    const text = mounted.toSvg({ width: 640, height: 320 })
    expect(text).toMatch(/^<svg xmlns="http:\/\/www.w3.org\/2000\/svg" width="640" height="320"/)
    expect(text).not.toContain('var(')
  })

  it('leaves the page as it was once destroyed', async () => {
    host.innerHTML = '<p>Before</p>'
    // Vue clears the element it is mounted in: the paragraph is only for the two others.
    const kept = mount === mountVue ? '' : '<p>Before</p>'
    await start()
    mounted.destroy()
    mounted.update({ spec: INPUT.spec })
    await settled()
    expect(host.innerHTML.replace('<!---->', '')).toBe(kept)
  })

  it('keeps two charts apart', async () => {
    const other = document.createElement('div')
    document.body.append(other)
    await start()
    const second = mount(
      other,
      { ...INPUT, options: { size: { width: 100, height: 100 } } },
      {
        pick: () => {},
        state: () => {},
      },
    )
    await settled()
    await settled()
    expect(host.querySelector('svg')?.getAttribute('width')).toBe('400')
    expect(other.querySelector('svg')?.getAttribute('width')).toBe('100')
    second.destroy()
    expect(host.querySelector('svg')).not.toBeNull()
    other.remove()
  })
})

describe('core', () => {
  it('follows the size of its container, once it is shown', async () => {
    const host = document.createElement('div')
    document.body.append(host)
    let resized = () => {}
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(callback: () => void) {
          resized = callback
        }
        observe() {}
        disconnect() {}
      },
    )
    const chart = createChart(host, { ...INPUT, options: {} })
    vi.unstubAllGlobals()
    await settled()
    await settled()
    expect(host.querySelector('svg')).toBeNull()
    const root = host.querySelector('.abscisse') as HTMLElement
    Object.defineProperties(root, {
      clientWidth: { value: 500, configurable: true },
      clientHeight: { value: 250 },
    })
    resized()
    expect(host.querySelector('svg')?.getAttribute('width')).toBe('500')
    Object.defineProperty(root, 'clientWidth', { value: 320 })
    resized()
    expect(host.querySelector('svg')?.getAttribute('viewBox')).toBe('0 0 320 250')
    chart.destroy()
  })

  it('does not draw old figures again over an error', async () => {
    const host = document.createElement('div')
    const chart = createChart(host, INPUT)
    await settled()
    await settled()
    const spec: ChartInput['spec'] = { ...INPUT.spec, stack: 'value' }
    const axes = { y: { scale: 'log' as const } }
    chart.update({ spec, options: { ...INPUT.options, axes } })
    await settled()
    expect(host.textContent).toContain('a stack starts at 0')
    chart.destroy()
  })
})

describe('Vue component', () => {
  it('draws again when the JSON changes in place', async () => {
    const host = document.createElement('div')
    document.body.append(host)
    const options = reactive({ size: { width: 400, height: 200 }, line: { width: 2 } })
    const spec = reactive(structuredClone(INPUT.spec))
    const { data } = INPUT
    const app = createApp(() => h(AbscisseChart, { spec, data, options }))
    app.mount(host)
    await settled()
    await settled()
    options.line.width = 5
    await settled()
    expect(host.querySelector('path')?.getAttribute('stroke-width')).toBe('5')
    app.unmount()
    host.remove()
  })
})

describe('Vue component, its data', () => {
  let host: HTMLElement
  let app: App

  /**
   * Draws data, and gives the length of the drawing of its line.
   */
  const start = async (data: ChartData) => {
    const spec: ChartInput['spec'] = { kind: 'line', x: { field: 'm' }, y: [{ field: 'n' }] }
    host = document.createElement('div')
    document.body.append(host)
    app = createApp(() => h(AbscisseChart, { spec, data, options: INPUT.options }))
    app.mount(host)
    await settled()
    await settled()
  }
  const line = () => host.querySelector('path')?.getAttribute('d')
  const rows = () => [
    { m: 'a', n: 1 },
    { m: 'b', n: 2 },
  ]
  afterEach(() => {
    app.unmount()
    host.remove()
  })

  it('draws a row added, taken away or changed', async () => {
    const data = reactive(rows())
    await start(data)
    const first = line()
    data.push({ m: 'c', n: 3 })
    await settled()
    await settled()
    const three = line()
    expect(three).not.toBe(first)
    data[2]!.n = 1
    await settled()
    await settled()
    expect(line()).not.toBe(three)
    data.pop()
    await settled()
    await settled()
    expect(line()).toBe(first)
  })

  it('draws a value changed in a column', async () => {
    const data = reactive({ m: ['a', 'b'], n: [1, 2] })
    await start(data)
    const first = line()
    data.n[0] = 2
    await settled()
    await settled()
    expect(line()).not.toBe(first)
  })

  it('reads once for all the changes of a task', async () => {
    const data = reactive(rows())
    await start(data)
    const redrawn = vi.fn<() => void>()
    new MutationObserver(redrawn).observe(host, { childList: true, subtree: true })
    for (let row = 0; row < 20; row++) data.push({ m: `c${row}`, n: row })
    await settled()
    await settled()
    expect(redrawn).toHaveBeenCalledOnce()
  })

  it('watches neither a source nor data that are not reactive', async () => {
    const data = reactive(rows())
    const source = dataSource(data)
    const read = vi.spyOn(source, 'read')
    await start(source)
    data.push({ m: 'c', n: 3 })
    await settled()
    await settled()
    expect(read).toHaveBeenCalledOnce()
  })
})

describe('HTML element', () => {
  it('reads its attributes, for a page written by a server', async () => {
    const host = document.createElement('div')
    document.body.append(host)
    const spec = { kind: 'line', x: { field: 'm' }, y: [{ field: 'n' }] }
    const data = [
      { m: 'a', n: 1 },
      { m: 'b', n: 2 },
    ]
    const element: AbscisseChartElement = document.createElement('abscisse-chart')
    element.setAttribute('spec', JSON.stringify(spec))
    element.setAttribute('data', JSON.stringify(data))
    element.setAttribute('options', '{"size":{"width":300,"height":100}}')
    host.append(element)
    await settled()
    await settled()
    expect(element.querySelectorAll('path')).toHaveLength(1)
    element.setAttribute('spec', '{ kind')
    await settled()
    expect(element.textContent).toBe(
      'spec is "{ kind": give { kind: "line", x: { field: "month" }, y: [{ field: "amount" }] }',
    )
    host.remove()
  })

  it('keeps its chart when it moves in the page', async () => {
    const element = document.createElement('abscisse-chart')
    Object.assign(element, INPUT)
    document.body.append(element)
    await settled()
    document.body.prepend(element)
    await settled()
    await settled()
    expect(element.querySelectorAll('svg')).toHaveLength(1)
    element.remove()
    expect(element.childElementCount).toBe(0)
  })
})
