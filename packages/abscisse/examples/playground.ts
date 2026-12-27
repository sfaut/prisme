/**
 * The arrangements of the units, set by hand: each control changes one option, and the options are
 * written beside the chart.
 */

import { type Chart, type ChartOptions, createChart, dataSource, type UnitOptions } from 'abscisse'

import { METABASE } from './palette'
import { FORM, FORMS } from './units'

/**
 * A control: its option, its name, and the arrangements that it changes.
 */
interface Control {
  name: keyof UnitOptions
  text: string
  for?: (layout: string) => boolean
  range?: readonly [min: number, max: number, step: number]
  choices?: readonly string[]

  /**
   * Does the start of the range leave the choice to the chart?
   */
  auto?: boolean
}

const seated = (layout: string) => layout === 'circle' || layout === 'half-circle'
const apart = (layout: string) => layout === 'groups' || layout === 'columns'
const gridded = (layout: string) => layout === 'grid' || layout === 'columns'

const CONTROLS: readonly Control[] = [
  { name: 'layout', text: 'Arrangement', choices: namesOf('Arrangements') },
  { name: 'shape', text: 'Shape of the marks', choices: namesOf('Shapes') },
  { name: 'gap', text: 'Room between the marks', range: [0, 0.8, 0.05] },
  {
    name: 'fill',
    text: 'Order of the parts',
    for: (layout) => !apart(layout),
    choices: ['auto', 'down', 'up', 'right'],
  },
  { name: 'marksPerRow', text: 'Marks of a row', for: gridded, range: [0, 40, 1], auto: true },
  {
    name: 'sweep',
    text: 'Part of the circle, in degrees',
    for: seated,
    range: [0, 360, 10],
    auto: true,
  },
  { name: 'hole', text: 'Hole', for: seated, range: [0, 0.9, 0.05] },
  { name: 'rows', text: 'Rows of seats', for: seated, range: [0, 16, 1], auto: true },
  {
    name: 'rotation',
    text: 'Rotation, in degrees',
    for: (layout) => !apart(layout) && layout !== 'grid',
    range: [-180, 180, 5],
  },
  {
    name: 'neckWidth',
    text: 'Width of the neck',
    for: (one) => one === 'funnel',
    range: [0.05, 1, 0.05],
  },
  {
    name: 'neckHeight',
    text: 'Height of the neck',
    for: (one) => one === 'funnel',
    range: [0, 0.9, 0.05],
  },
  { name: 'partsPerRow', text: 'Parts side by side', for: apart, range: [0, 4, 1], auto: true },
  { name: 'names', text: 'Names', for: apart, choices: ['true', 'false'] },
]

/**
 * Names of the small charts of a title.
 *
 * @param title Title.
 */
function namesOf(title: string): string[] {
  return (FORMS[title] ?? []).map(({ name }) => name)
}

/**
 * Shows the controls and their chart.
 *
 * @param place Where they go.
 * @returns The chart.
 */
export function showPlayground(place: Element): Chart {
  const unit: Record<string, unknown> = {
    layout: 'half-circle',
    shape: 'circle',
    by: 'share',
    marks: 200,
  }
  const article = document.createElement('article')
  article.id = `${place.id}-playground`
  article.innerHTML = `<h3>Set the arrangement</h3>
    <p>Every arrangement has its settings. One left alone is chosen after the room and the marks.</p>
    <div class="chart"></div><form class="controls"></form><pre class="whole" tabindex="0"></pre>`
  place.querySelector('article')?.before(article)
  const [holder, form, code] = ['.chart', 'form', 'pre'].map(
    (one) => article.querySelector(one) as HTMLElement,
  ) as [HTMLElement, HTMLElement, HTMLElement]
  const optionsNow = (): ChartOptions => ({ colors: METABASE, unit: unit as UnitOptions })
  const chart = createChart(holder, {
    spec: FORM.spec,
    provider: dataSource(FORM.data),
    options: optionsNow(),
  })
  const rows = CONTROLS.map((control) => {
    const label = document.createElement('label')
    const { name, text, choices, range, auto = false } = control
    const input = document.createElement(choices === undefined ? 'input' : 'select')
    label.append(text, input)
    if (input instanceof HTMLSelectElement) {
      for (const choice of choices ?? []) input.add(new Option(choice))
      input.value = String(unit[name] ?? choices?.[0])
    } else {
      const [min = 0, max = 0, step = 1] = range ?? []
      Object.assign(input, { type: 'range', min, max, step, value: Math.max(min, 0) })
      if (name === 'gap') input.value = '0.15'
    }
    input.addEventListener('input', () => {
      const { value } = input
      unit[name] =
        choices === undefined
          ? auto && Number(value) === 0
            ? 'auto'
            : Number(value)
          : value === 'true' || (value === 'false' ? false : value)
      draw()
    })
    form.append(label)
    return { label, control }
  })
  /**
   * Draws the options, and shows the controls of the arrangement alone.
   */
  function draw(): void {
    const layout = String(unit.layout)
    const own = rows.filter(({ label, control }) => {
      label.hidden = control.for?.(layout) === false
      return label.hidden
    })
    for (const { control } of own) delete unit[control.name]
    chart.update({ options: optionsNow() })
    code.textContent = JSON.stringify({ unit }, null, 2)
  }
  draw()
  return chart
}
