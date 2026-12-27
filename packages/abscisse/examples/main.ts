/**
 * The page of the examples: the core in a plain page, then the HTML element.
 */

import { createChart, dataProvider } from 'abscisse'
import 'abscisse/element'

import { type Example, EXAMPLES } from './cases'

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
 * Shows an example: its chart, its JSON, and the point clicked.
 *
 * @param example Example.
 */
function show({ title, text, data, spec, options }: Example): void {
  const article = document.createElement('article')
  const chart = make('div', '', 'chart')
  const told = make('p', '', 'told')
  told.setAttribute('role', 'status')
  const code = make('pre', JSON.stringify({ spec, options }, null, 2))
  code.tabIndex = 0
  article.append(make('h2', title), make('p', text), chart, code, told)
  document.querySelector('#cases')?.append(article)
  createChart(chart, {
    spec,
    provider: dataProvider(data),
    ...(options === undefined ? {} : { options }),
  }).on('pick', (picked) => (told.textContent = `Clicked: ${JSON.stringify(picked)}`))
}

EXAMPLES.forEach(show)

const chart = document.querySelector('#chart') as HTMLElement
const state = document.querySelector('#state') as HTMLElement
chart.addEventListener('abscisse-state', (event) => {
  state.textContent = `State: ${(event as CustomEvent<{ state: string }>).detail.state}`
})
const [first] = EXAMPLES
const texts = { spec: first?.spec, options: { line: { width: 3 } }, data: first?.data }
for (const [name, value] of Object.entries(texts)) {
  const field = document.querySelector(`#${name}`) as HTMLTextAreaElement
  const write = () => chart.setAttribute(name, field.value)
  field.value = JSON.stringify(value, null, 2)
  field.addEventListener('input', write)
  write()
}
