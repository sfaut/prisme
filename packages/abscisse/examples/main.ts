/**
 * The page of the examples: the core in a plain page, then the HTML element.
 */

import { type Chart, createChart, dataProvider } from 'abscisse'
import 'abscisse/element'

import { AROUND } from './around'
import { BARS } from './bars'
import type { Example } from './example'
import { describe, format } from './french'
import { FLOWS } from './flows'
import { FUNNEL } from './funnel'
import { HISTOGRAM } from './histogram'
import { LINES } from './lines'
import { METABASE } from './palette'
import { RADAR } from './radar'
import { RANKS } from './ranks'
import { PIE } from './pie'

/**
 * Makes an element with a text.
 *
 * @param name Name of the element.
 * @param text Its text.
 * @param className Its class.
 */
function make(name: string, text = '', className = ''): HTMLElement {
  const element = document.createElement(name)
  element.textContent = text
  element.className = className
  return element
}

/**
 * Texts of the library itself.
 */
const NEUTRAL = { format: undefined, describe: undefined }

/**
 * The charts of the page.
 */
const charts: Chart[] = []

/**
 * Shows an example: its chart, its JSON, and the point clicked.
 *
 * @param example Example.
 * @param place Where it goes.
 */
function show({ title, text, data, spec, options }: Example, place: Element): void {
  const article = document.createElement('article')
  const chart = make('div', '', 'chart')
  const told = make('p', '', 'told')
  told.setAttribute('role', 'status')
  const code = make('pre', JSON.stringify({ spec, options }, null, 2))
  code.tabIndex = 0
  article.append(make('h3', title), make('p', text), chart, code, told)
  place.append(article)
  const drawn = createChart(chart, {
    spec,
    provider: dataProvider(data),
    options: { colors: METABASE, ...options },
  })
  drawn.on('pick', (picked) => (told.textContent = `Clicked: ${JSON.stringify(picked)}`))
  charts.push(drawn)
}

for (const [id, examples] of Object.entries({
  funnel: FUNNEL,
  radar: RADAR,
  ranks: RANKS,
  flows: FLOWS,
  histogram: HISTOGRAM,
  pie: PIE,
  around: AROUND,
  bars: BARS,
  lines: LINES,
})) {
  const place = document.querySelector(`#${id}`) as Element
  for (const example of examples) show(example, place)
}

document.querySelector('#french')?.addEventListener('change', (event) => {
  const { checked } = event.target as HTMLInputElement
  for (const one of charts) one.update(checked ? { format, describe } : NEUTRAL)
})

const chart = document.querySelector('#chart') as HTMLElement
const state = document.querySelector('#state') as HTMLElement
chart.addEventListener('abscisse-state', (event) => {
  state.textContent = `State: ${(event as CustomEvent<{ state: string }>).detail.state}`
})
const [first] = BARS
const texts = {
  spec: first?.spec,
  options: { bar: { radius: 3 }, colors: METABASE.slice(0, 8) },
  data: first?.data,
}
for (const [name, value] of Object.entries(texts)) {
  const field = document.querySelector(`#${name}`) as HTMLTextAreaElement
  const write = () => chart.setAttribute(name, field.value)
  field.value = JSON.stringify(value, null, 2)
  field.addEventListener('input', write)
  write()
}
