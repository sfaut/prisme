/**
 * The page of the examples: the core in a plain page, then the HTML element.
 */

import { type Chart, type ChartOptions, createChart, dataProvider } from 'abscisse'
import 'abscisse/element'

import { AROUND } from './around'
import { BARS } from './bars'
import type { Example } from './example'
import { describe, format } from './french'
import { FLOWS } from './flows'
import { FUNNEL } from './funnel'
import { GAUGE } from './gauge'
import { HEATMAP } from './heatmap'
import { HISTOGRAM } from './histogram'
import { LINES } from './lines'
import { METABASE } from './palette'
import { showPlayground } from './playground'
import { RADAR } from './radar'
import { RANKS } from './ranks'
import { PIE } from './pie'
import { FORM, FORMS, UNITS, WAFFLES } from './units'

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
  article.id = `${place.id}-${place.querySelectorAll('article').length + 1}`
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
  gauge: GAUGE,
  units: UNITS,
  waffle: WAFFLES,
  heatmap: HEATMAP,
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

/**
 * Shows every form of the units, one small chart each.
 *
 * @param place Where they go.
 */
function showForms(place: Element): void {
  for (const [title, forms] of Object.entries(FORMS)) {
    const article = make('article', '', 'forms')
    article.id = `${place.id}-${title.toLowerCase()}`
    const list = make('div', '', 'gallery')
    article.append(make('h3', title), list)
    place.append(article)
    for (const { name, options } of forms) {
      const figure = document.createElement('figure')
      const chart = make('div', '', 'small')
      figure.append(chart, make('figcaption', name))
      list.append(figure)
      const own: ChartOptions = { colors: METABASE, legend: { place: 'none' }, ...options }
      charts.push(createChart(chart, { ...FORM, provider: dataProvider(FORM.data), options: own }))
    }
  }
}
showForms(document.querySelector('#units') as Element)
charts.push(showPlayground(document.querySelector('#units') as Element))

/**
 * Writes the table of contents: the kinds, and the examples of the one being read.
 */
function writeContents(): void {
  const list = document.querySelector('#contents ul') as Element
  const sections = [...document.querySelectorAll('section[id]')]
  const link = (target: Element, title: string) => {
    const item = make('li')
    const anchor = document.createElement('a')
    anchor.href = `#${target.id}`
    anchor.textContent = title
    item.append(anchor)
    return item
  }
  const items = sections.map((section) => {
    const item = link(section, section.querySelector('h2')?.textContent ?? '')
    const own = make('ul')
    for (const article of section.querySelectorAll('article')) {
      own.append(link(article, article.querySelector('h3')?.textContent ?? ''))
    }
    if (own.childElementCount > 0) item.append(own)
    list.append(item)
    return item
  })
  const follow = () => {
    const past = sections.findLastIndex((one) => one.getBoundingClientRect().top < innerHeight / 3)
    items.forEach((item, index) => {
      if (index === Math.max(0, past)) item.setAttribute('aria-current', 'true')
      else item.removeAttribute('aria-current')
    })
  }
  addEventListener('scroll', follow, { passive: true })
  follow()
}
writeContents()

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
