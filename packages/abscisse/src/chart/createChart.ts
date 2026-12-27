/**
 * Life of a chart: its settings are checked, the question goes to the provider, the answer is
 * prepared, placed and drawn, then drawn again when something changes. The figures are read again
 * only when the question or the provider changes; an answer no longer awaited is given up.
 */

import type { Chart, ChartInput, ChartState, ValueFormat } from '../contracts/chart'
import type { ChartTable, DataQuery } from '../contracts/data'
import type { ChartSpec } from '../contracts/spec'
import { checkQuestion, questionOf } from '../data/question'
import { checkTable } from '../data/table'
import { shortOf } from '../dates/names'
import { toElement, toText } from '../draw/svg'
import { type Colors, PAGE, resolve, resolveColor } from '../draw/theme'
import { ChartError, type ChartMessage, describeInEnglish } from '../messages'
import { layout, messageScene } from '../scene/layout'
import { measureIn } from '../scene/measure'
import { type Model, modelOf } from '../scene/model'
import type { Scene } from '../scene/shapes'
import { type SettledOptions, settleOptions } from '../settings/schema'
import { number } from '../settings/rules'
import { settleSpec } from '../settings/spec'
import { createEmitter } from './events'
import { spotAt } from './pick'
import { createStage } from './stage'

/**
 * Delay before a chart says that it waits, in milliseconds: a quick answer shows no flash.
 */
const WAIT_DELAY = 300

/**
 * Writes a value as it is, a date without what the row under it says, a share with its sign.
 *
 * @param value Value.
 * @param _field Its column.
 * @param place Where it is written.
 */
const asIs: ValueFormat = (value, _field, place) => {
  if (place === 'share' && typeof value === 'number') return `${Math.round(value * 10) / 10}%`
  return place === 'tick' ? shortOf(String(value)) : String(value)
}

/**
 * The error of a chart: its own, or the reason a provider gives.
 *
 * @param error What was thrown.
 */
function asChartError(error: unknown): ChartError {
  if (error instanceof ChartError) return error
  const reason = error instanceof Error ? error.message : String(error)
  return new ChartError('read-failed', { reason })
}

/**
 * Draws a chart in an element, whose other content is left in place.
 *
 * A wrong setting, a wrong data or a provider that fails show their message in place of the
 * chart, and are told by the event `state`.
 *
 * @param element Element that receives the chart, and gives it its size.
 * @param input What to draw, where the figures come from, and how to draw them.
 */
export function createChart(element: HTMLElement, input: ChartInput): Chart {
  const emitter = createEmitter()
  const stage = createStage(element, () => {
    if (!scheduled) draw()
  })
  const given: ChartInput = { ...input }
  // The first pass comes after the current task: the application can listen before it.
  const changed = new Set<string>(['spec', 'provider', 'options'])
  let spec: ChartSpec | null = null
  let options: SettledOptions | null = null
  let query: DataQuery | null = null
  let table: ChartTable | null = null
  let model: Model | null = null
  let scene: Scene | null = null
  let state: ChartState = { state: 'waiting' }
  let reading: AbortController | null = null
  let timer: ReturnType<typeof setTimeout> | undefined
  let scheduled = false
  let destroyed = false

  const describe = (message: ChartMessage) =>
    given.describe?.(message) ?? describeInEnglish(message)

  /**
   * Tells a state, once.
   *
   * @param next State.
   */
  function enter(next: ChartState): void {
    const same = next.state === state.state && next.state !== 'error'
    state = next
    if (!same || next.state === 'waiting') emitter.emit('state', next)
  }

  /**
   * Shows an error in place of the chart.
   *
   * @param error What was thrown.
   */
  function fail(error: unknown): void {
    const { detail } = asChartError(error)
    // The figures drawn before must not come back over the error, on a change of size for example.
    model = null
    scene = null
    stage.wait(false)
    stage.show(describe(detail), PAGE.error)
    enter({ state: 'error', message: detail })
  }

  /**
   * Stops the reading under way, if any.
   */
  function stopReading(): void {
    clearTimeout(timer)
    reading?.abort()
    reading = null
  }

  /**
   * Plans a pass, one for all the changes of a task.
   */
  function schedule(): void {
    if (scheduled) return
    scheduled = true
    queueMicrotask(() => {
      scheduled = false
      if (!destroyed) pass()
    })
  }

  /**
   * Takes the changes into account: settings, question, then the reading if it is needed.
   */
  function pass(): void {
    const provider = changed.has('provider')
    try {
      if (changed.has('spec')) spec = null
      if (changed.has('options')) options = null
      changed.clear()
      spec ??= settleSpec(given.spec)
      options ??= settleOptions(given.options)
      stage.resize(options.size)
      const next = questionOf(spec)
      if (typeof given.provider?.read !== 'function') {
        const expected = 'a provider, dataProvider(rows) for example'
        throw new ChartError('setting-missing', { path: 'provider', expected })
      }
      checkQuestion(next, given.provider.capabilities)
      const same = !provider && JSON.stringify(next) === JSON.stringify(query)
      query = next
      if (!same || (table === null && reading === null)) return read(next)
      if (table !== null) prepare(table, spec)
    } catch (error) {
      stopReading()
      // What was wrong is read again whole once it is right.
      if (spec === null) changed.add('spec')
      if (options === null) changed.add('options')
      if (provider) changed.add('provider')
      fail(error)
    }
  }

  /**
   * Asks the provider for the figures.
   *
   * @param asked Question.
   */
  function read(asked: DataQuery): void {
    stopReading()
    table = null
    const own = new AbortController()
    reading = own
    enter({ state: 'waiting' })
    timer = setTimeout(() => {
      if (scene === null) stage.show(describe({ code: 'waiting', values: {} }), PAGE.muted)
      stage.wait(true, scene !== null)
    }, WAIT_DELAY)
    const { provider } = given
    Promise.resolve()
      .then(() => provider.read(asked, own.signal))
      .then(
        (answer) => {
          if (reading !== own) return
          stopReading()
          try {
            table = checkTable(answer, asked)
            prepare(table, spec as ChartSpec)
          } catch (error) {
            fail(error)
          }
        },
        (error: unknown) => {
          if (reading !== own) return
          stopReading()
          fail(error)
        },
      )
  }

  /**
   * Prepares the figures, and draws them.
   *
   * @param answer Figures.
   * @param what What to draw.
   */
  function prepare(answer: ChartTable, what: ChartSpec): void {
    model = modelOf(answer, what)
    draw()
  }

  /**
   * Places the shapes at a size.
   *
   * @param figures Figures.
   * @param size Size of the drawing.
   * @param colors Colors and font.
   * @param font Font to measure the texts with.
   */
  function place(
    figures: Model,
    size: { width: number; height: number },
    colors: Colors,
    font: string,
  ): Scene {
    const settled = options as SettledOptions
    const series = settled.colors.map((color) =>
      colors === PAGE ? color : resolveColor(color, stage.root),
    )
    return layout(figures, {
      spec: spec as ChartSpec,
      options: { ...settled, colors: series },
      size,
      theme: colors,
      measure: measureIn(font),
      format: given.format ?? asIs,
      describe,
    })
  }

  /**
   * Draws the figures at the size of the container, or tells that there are none.
   */
  function draw(): void {
    if (destroyed || model === null || table === null || options === null) return
    try {
      stage.wait(false)
      if (isEmpty(model)) {
        scene = null
        stage.show(describe({ code: 'empty', values: {} }), PAGE.muted)
        return enter({ state: 'empty' })
      }
      const size = stage.room()
      if (size === null) return
      scene = place(model, size, PAGE, resolve(stage.root).font)
      stage.show(toElement(scene, PAGE.font, element.ownerDocument))
      enter({ state: 'drawn' })
    } catch (error) {
      fail(error)
    }
  }

  stage.root.addEventListener('click', (event) => {
    const svg = stage.root.firstElementChild
    if (state.state !== 'drawn' || options?.interactive !== true) return
    if (scene === null || model === null || svg === null) return
    const spot = spotAt(scene, svg, event)
    if (spot === null) return
    const x = model.x[spot.place] ?? null
    const series = spec?.series === undefined ? {} : { series: model.series[spot.series]?.name }
    emitter.emit('pick', { x, ...series })
  })
  schedule()

  return {
    update(change) {
      if (destroyed) return
      Object.assign(given, change)
      for (const key of Object.keys(change)) changed.add(key)
      schedule()
    },
    toSvg(size) {
      const width = number(0, 1).read(size?.width, 'size.width')
      const height = number(0, 1).read(size?.height, 'size.height')
      const colors = resolve(stage.root)
      if (model !== null && table !== null && options !== null && state.state === 'drawn') {
        return toText(place(model, { width, height }, colors, colors.font), colors.font)
      }
      const message = state.state === 'error' ? state.message : { code: state.state, values: {} }
      const color = state.state === 'error' ? colors.error : colors.muted
      return toText(messageScene(describe(message), { width, height }, color), colors.font)
    },
    on: emitter.on,
    destroy() {
      if (destroyed) return
      destroyed = true
      stopReading()
      stage.remove()
      emitter.clear()
    },
  }
}

/**
 * Whether there is nothing to draw: no value of X, or no figure.
 *
 * @param model Figures.
 */
function isEmpty({ x, series }: Model): boolean {
  return x.length === 0 || series.every(({ values }) => values.every((value) => value === null))
}
