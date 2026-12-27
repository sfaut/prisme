/**
 * Life of a chart: its settings are checked, the question goes to the provider, the answer is
 * prepared, placed and drawn, then drawn again when something changes. The figures are read again
 * only when the question or the provider changes; an answer no longer awaited is given up.
 */

import type { Chart, ChartInput, ChartState, ValueFormat } from '../contracts/chart'
import type { ChartTable, DataQuery, Value } from '../contracts/data'
import type { ChartSpec } from '../contracts/spec'
import { checkQuestion, questionOf, withClasses } from '../data/question'
import { checkTable } from '../data/table'
import { shortOf } from '../dates/names'
import { toElement, toText } from '../draw/svg'
import { type Colors, PAGE, resolve, resolveColor } from '../draw/theme'
import { ChartError, type ChartMessage, describeInEnglish } from '../messages'
import { layout, messageScene } from '../scene/layout'
import { measureIn } from '../scene/measure'
import { type Figures, figuresOf, isEmpty } from '../scene/figures'
import { pickedAt } from '../scene/flows/surface'
import { choose, type PieDrawing } from '../scene/pie/surface'
import type { Key } from '../scene/pie/tree'
import { textColorOn } from '../scene/ink'
import type { Setting } from '../scene/setting'
import type { Scene } from '../scene/shapes'
import { type CompleteOptions, completeOptions } from '../settings/schema'
import { number } from '../settings/rules'
import { completeSpec } from '../settings/spec'
import { createEmitter } from './events'
import { createReader } from './reader'
import { createStage } from './stage'

/**
 * Delay before a chart says that it waits, in milliseconds: a quick answer shows no flash.
 */
const WAIT_DELAY = 300

/**
 * Number of charts made so far, which gives each one a name of its own in the page.
 */
let made = 0

/**
 * Days of the week, from Monday.
 */
const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

/**
 * Writes a value as it is, a date without what the row under it says, a share with its sign.
 *
 * @param value Value.
 * @param _field Its column.
 * @param place Where it is written.
 */
const asIs: ValueFormat = (value, _field, place) => {
  if (place === 'share' && typeof value === 'number') return `${Math.round(value * 10) / 10}%`
  if (place === 'day-of-week') return WEEKDAYS[Number(value) - 1] ?? String(value)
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
  const reader = createReader(
    stage.root,
    ({ plot, pie, flows, podium, funnel, own }, { place, series }) => {
      if (state.state !== 'drawn') return
      if (own !== undefined) return emitter.emit('pick', own.pick(place))
      if (pie !== undefined) return pickSlice(pie, place)
      if (flows !== undefined) return emitter.emit('pick', pickedAt(flows, place))
      const standing = podium?.[place]
      if (standing !== undefined) return emitter.emit('pick', { x: null, series: standing.name })
      const step = funnel?.[place]
      if (step !== undefined) return emitter.emit('pick', { x: step.x })
      if (plot === null) return
      const x = plot.model.x[place] ?? null
      const name = spec?.series === undefined ? undefined : plot.model.series[series]?.name
      emitter.emit('pick', { x, ...(name === undefined ? {} : { series: name }) })
    },
  )
  const given: ChartInput = { ...input }
  made += 1
  const id = `abscisse-${made}`
  // The first pass comes after the current task: the application can listen before it.
  const changed = new Set<string>(['spec', 'provider', 'options'])
  let spec: ChartSpec | null = null
  let options: CompleteOptions | null = null
  // What is drawn once the settings have completed what is asked.
  let drawn: ChartSpec | null = null
  let query: DataQuery | null = null
  let table: ChartTable | null = null
  let model: Figures | null = null
  let zoom: Key[] = []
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
    // An error, or a new wait, is told each time.
    const again = next.state === 'error' || next.state === 'waiting'
    const same = !again && JSON.stringify(next) === JSON.stringify(state)
    state = next
    if (!same) emitter.emit('state', next)
  }

  /**
   * Tells the slice of a pie that is chosen, and shows what it is made of, or goes back.
   *
   * @param pie Drawing.
   * @param place Slice, or the center.
   */
  function pickSlice(pie: PieDrawing, place: number): void {
    const { values, zoom: next } = choose(pie, place)
    if (values !== null) {
      const [x = null, ...levels] = values as Value[]
      emitter.emit('pick', { x, ...(levels.length === 0 ? {} : { levels }) })
    }
    // The application may have changed the chart as it was told.
    if (next === null || state.state !== 'drawn') return
    zoom = next
    draw()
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
    reader.clear()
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
      spec ??= completeSpec(given.spec)
      options ??= completeOptions(given.options)
      stage.resize(options.size)
      drawn = withClasses(spec, options)
      const next = questionOf(drawn)
      if (typeof given.provider?.read !== 'function') {
        const expected = 'a provider, dataProvider(rows) for example'
        throw new ChartError('setting-missing', { path: 'provider', expected })
      }
      checkQuestion(next, given.provider.capabilities)
      const asked = JSON.stringify(next) === JSON.stringify(query)
      if (!asked) zoom = []
      const same = !provider && asked
      query = next
      if (!same || (table === null && reading === null)) return read(next)
      if (table !== null) prepare(table, drawn)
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
            prepare(table, drawn as ChartSpec)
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
    model = figuresOf(answer, what)
    draw()
  }

  /**
   * Gathers what a layout needs, at a size.
   *
   * @param size Size of the drawing.
   * @param colors Colors and font.
   * @param font Font to measure the texts with.
   */
  function settingOf(
    size: { width: number; height: number },
    colors: Colors,
    font: string,
  ): Setting {
    const settled = options as CompleteOptions
    const { surface } = resolve(stage.root)
    const written = (color: string) => (colors === PAGE ? color : resolveColor(color, stage.root))
    const byName = Object.entries(settled.colorsByName).map(([name, color]) => [
      name,
      written(color),
    ])
    return {
      spec: drawn as ChartSpec,
      options: {
        ...settled,
        colors: settled.colors.map(written),
        colorsByName: Object.fromEntries(byName) as Record<string, string>,
      },
      size,
      theme: colors,
      measure: measureIn(font),
      pixel: 1 / (stage.root.ownerDocument.defaultView?.devicePixelRatio || 1),
      format: given.format ?? asIs,
      describe,
      id,
      ink: (color, opacity) => textColorOn(resolveColor(color, stage.root), opacity, surface),
      zoom,
    }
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
        reader.clear()
        stage.show(describe({ code: 'empty', values: {} }), PAGE.muted)
        return enter({ state: 'empty' })
      }
      const size = stage.room()
      if (size === null) return
      const setting = settingOf(size, PAGE, resolve(stage.root).font)
      scene = layout(model, setting)
      const svg = toElement(scene, PAGE.font, element.ownerDocument)
      const focused = stage.root.contains(element.ownerDocument.activeElement)
      stage.show(svg)
      reader.show(scene, setting, svg)
      // The drawing is another element: who was reading it with the keyboard stays there.
      if (focused) svg.focus({ preventScroll: true })
      enter({ state: 'drawn', series: scene.series })
    } catch (error) {
      fail(error)
    }
  }

  // The page follows the system by itself; the texts over the colors are chosen again.
  const scheme = element.ownerDocument.defaultView?.matchMedia?.('(prefers-color-scheme: dark)')
  scheme?.addEventListener('change', draw)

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
        return toText(layout(model, settingOf({ width, height }, colors, colors.font)), colors.font)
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
      scheme?.removeEventListener('change', draw)
      reader.destroy()
      stage.remove()
      emitter.clear()
    },
  }
}
