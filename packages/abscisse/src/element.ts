/**
 * The chart as an HTML element, `<abscisse-chart>`, for a plain page, htmx and the frameworks
 * without a wrapper. Importing this module defines the element.
 *
 * The input is given by properties (`spec`, `provider`, `options`, `format`, `describe`), or by
 * attributes in JSON (`spec`, `options`, and `data`, rows or columns) for a page written by a
 * server; an attribute changed takes the place of its property. The events are `abscisse-pick` and
 * `abscisse-state`, whose `detail` is that of the chart.
 */

import { createChart } from './chart/createChart'
import type { Chart, ChartEvents, ChartInput } from './contracts/chart'
import type { DataSource } from './contracts/data'
import type { Size } from './contracts/options'
import { dataSource } from './data/provider'

/**
 * Name of the element.
 */
const NAME = 'abscisse-chart'

/**
 * Attributes in JSON.
 */
const ATTRIBUTES = ['spec', 'options', 'data'] as const

/**
 * Properties of the input.
 */
const PROPERTIES = ['spec', 'provider', 'options', 'format', 'describe'] as const

/**
 * Where there is no page, on a server, the module is still imported: nothing is defined there.
 */
const Base = globalThis.HTMLElement ?? (class {} as typeof HTMLElement)

/**
 * Reads the JSON of an attribute. A text that is not JSON stays as it is: the chart refuses it, and
 * says what it expects.
 *
 * @param text Text of the attribute.
 */
function parse(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return text
  }
}

export class AbscisseChartElement extends Base {
  static readonly observedAttributes = ATTRIBUTES

  readonly #input: Partial<ChartInput> = {}
  #chart: Chart | null = null

  get spec(): ChartInput['spec'] | undefined {
    return this.#input.spec
  }

  set spec(spec: ChartInput['spec'] | undefined) {
    this.#change({ spec })
  }

  get provider(): DataSource | undefined {
    return this.#input.provider
  }

  set provider(provider: DataSource | undefined) {
    this.#change({ provider })
  }

  get options(): ChartInput['options'] {
    return this.#input.options
  }

  set options(options: ChartInput['options']) {
    this.#change({ options })
  }

  get format(): ChartInput['format'] {
    return this.#input.format
  }

  set format(format: ChartInput['format']) {
    this.#change({ format })
  }

  get describe(): ChartInput['describe'] {
    return this.#input.describe
  }

  set describe(describe: ChartInput['describe']) {
    this.#change({ describe })
  }

  /**
   * The drawing as a text, for an export.
   *
   * @param size Size of the drawing.
   */
  toSvg(size: Size): string {
    return this.#chart?.toSvg(size) ?? ''
  }

  attributeChangedCallback(
    name: (typeof ATTRIBUTES)[number],
    _: string | null,
    text: string | null,
  ) {
    const value = text === null ? undefined : parse(text)
    if (name !== 'data') this.#change({ [name]: value })
    else this.#change({ provider: value === undefined ? undefined : dataSource(value as never) })
  }

  connectedCallback() {
    // A property set before the module was loaded hides the accessor: it is given back to it.
    const own = this as unknown as Record<string, unknown>
    for (const name of PROPERTIES) {
      if (!Object.hasOwn(this, name)) continue
      const value = own[name]
      delete own[name]
      own[name] = value
    }
    if (getComputedStyle(this).display === 'inline') this.style.display = 'block'
    // What is missing shows as an error of the chart, which names it.
    this.#chart = createChart(this, this.#input as ChartInput)
    this.#chart.on('pick', (detail) => this.#tell('pick', detail))
    this.#chart.on('state', (detail) => this.#tell('state', detail))
  }

  disconnectedCallback() {
    this.#chart?.destroy()
    this.#chart = null
  }

  /**
   * Keeps a change, and draws it when the element is in a page.
   *
   * @param change Change.
   */
  #change(change: { [Key in keyof ChartInput]?: ChartInput[Key] | undefined }) {
    Object.assign(this.#input, change)
    this.#chart?.update(change as Partial<ChartInput>)
  }

  /**
   * Tells an event of the chart to the page.
   *
   * @param name Event.
   * @param detail What it tells.
   */
  #tell<Name extends keyof ChartEvents>(name: Name, detail: ChartEvents[Name]) {
    this.dispatchEvent(new CustomEvent(`abscisse-${name}`, { detail, bubbles: true }))
  }
}

if (typeof customElements !== 'undefined' && customElements.get(NAME) === undefined) {
  customElements.define(NAME, AbscisseChartElement)
}

declare global {
  interface HTMLElementTagNameMap {
    [NAME]: AbscisseChartElement
  }
}
