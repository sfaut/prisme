import { type ChartOptions, completeOptions } from 'abscisse'
import { describe, expect, it } from 'vitest'

import { type Setting, SETTINGS } from '../catalog'
import { KINDS } from '../kinds'
import { chartOptions, type ChartValues, valueNamed, withValue } from '../values'

/**
 * Reads the value at a path of the options.
 *
 * @param options Options.
 * @param path Path, `line.width`.
 */
function at(options: object, path: string): unknown {
  return path
    .split('.')
    .reduce<unknown>((level, key) => (level as Record<string, unknown> | undefined)?.[key], options)
}

/**
 * Setting of the catalog.
 *
 * @param name Its name.
 */
function setting(name: string): Setting {
  return SETTINGS.get(name)!
}

describe('catalog', () => {
  it.each(KINDS.map(({ value }) => value))(
    'keeps the defaults of Abscisse for the kind %s',
    (kind) => {
      const settled = completeOptions(undefined)
      const made = chartOptions(kind, {}, [])
      const differences = [...SETTINGS.values()]
        .filter(({ option, kinds }) => option !== null && (kinds?.includes(kind) ?? true))
        // The hole is what makes a donut of a pie, and the square a waffle of units.
        .filter(({ name }) => name !== 'pie.hole' && !(kind === 'waffle' && name === 'unit.shape'))
        .filter(({ name, path = name }) => {
          const [own, library] = [at(made, path), at(settled, path)]
          return JSON.stringify(own || null) !== JSON.stringify(library || null)
        })
        .map(({ name }) => name)
      expect(differences).toEqual([])
    },
  )

  it.each(KINDS.map(({ value }) => value))('gives options accepted for the kind %s', (kind) => {
    expect(() => completeOptions(chartOptions(kind, {}, []))).not.toThrow()
  })

  it('gives every choice as an option accepted', () => {
    const refused: string[] = []
    for (const { name, control, kinds } of SETTINGS.values()) {
      const values =
        control.type === 'choice'
          ? control.choices.map(([value]) => value)
          : control.type === 'number'
            ? [control.min, control.max]
            : []
      for (const value of values) {
        try {
          completeOptions(chartOptions(kinds?.[0] ?? 'line', { [name]: value }, []))
        } catch {
          refused.push(`${name}: ${value}`)
        }
      }
    }
    expect(refused).toEqual([])
  })
})

describe('withValue', () => {
  it('keeps a value that differs from the default, and forgets it otherwise', () => {
    const changed = withValue({}, setting('line.width'), 4)
    expect(changed).toEqual({ 'line.width': 4 })
    expect(withValue(changed, setting('line.width'), 2)).toEqual({})
  })

  it('keeps for a chart the default that the preferences changed', () => {
    const preferences = { 'line.width': 4 }
    expect(withValue({}, setting('line.width'), 4, preferences)).toEqual({})
    expect(withValue({}, setting('line.width'), 2, preferences)).toEqual({ 'line.width': 2 })
  })
})

describe('valueNamed', () => {
  it.each([
    ['line.width', 99, 2],
    ['line.curve', 'wavy', 'straight'],
    ['title.color', 'red', ''],
    ['title.color', '#C0A3F5', '#C0A3F5'],
  ])('reads %s saved as %s', (name, saved, read) => {
    expect(valueNamed(name, { [name]: saved })).toBe(read)
  })
})

describe('chartOptions', () => {
  it('writes a percentage as a share, and leaves out what the kind does not use', () => {
    const values = { 'line.areaOpacity': 40, 'line.width': 3 }
    const lines: ChartOptions = chartOptions('line', values, [])
    expect(lines.line?.areaOpacity).toBe(0.4)
    expect(lines.line?.width).toBe(3)
    expect(chartOptions('pie', values, []).line).toBeUndefined()
  })

  it('makes a hole in a donut alone', () => {
    expect(chartOptions('pie', { 'pie.hole': 50 }, []).pie?.hole).toBeFalsy()
    expect(chartOptions('donut', { 'pie.hole': 50 }, []).pie?.hole).toBe(0.5)
  })

  it('makes a waffle of units, and a calendar of a heatmap', () => {
    const waffle = chartOptions('waffle', { 'unit.layout': 'half-circle', 'unit.by': 'value' }, [])
    expect(waffle.unit).toMatchObject({ shape: 'square', by: 'share' })
    expect(waffle.unit?.layout).toBeUndefined()
    expect(chartOptions('calendar', {}, []).heatmap?.layout).toBe('calendar')
  })

  it('draws the usual mark until a path or an image is given', () => {
    const shape = (values: ChartValues) => chartOptions('unit', values, []).unit?.shape
    expect(shape({ 'unit.shape': 'path' })).toBe('circle')
    expect(shape({ 'unit.shape': 'path', 'unit.shape.path': 'M0 0H24V24Z' })).toEqual({
      path: 'M0 0H24V24Z',
      viewBox: [0, 0, 24, 24],
    })
    const image = 'data:image/png;base64,AAAA'
    const own = { 'unit.shape': 'image', 'unit.shape.image': image }
    expect(shape(own)).toEqual({ image, tinted: true })
    expect(shape({ ...own, 'unit.shape.image': 'javascript:alert(1)' })).toBe('circle')
  })

  it('puts the zones of a dial one after another, those without an end left out', () => {
    const zones = ['80|#222222|High', '|#333333|', '50|#111111|Low', '5|#444444|']
    const { gauge } = chartOptions('gauge', { 'gauge.min': 10, 'gauge.zones': zones }, [])
    expect(gauge?.zones).toEqual([
      { from: 10, to: 50, color: '#111111', label: 'Low' },
      { from: 50, to: 80, color: '#222222', label: 'High' },
    ])
  })

  it('draws with the palette of the user, the default one once it is deleted', () => {
    const own = { id: 'own-1', name: 'A', colors: [['#111111', '#222222', '#333333']] } as const
    const palettes = [{ ...own, colors: own.colors.map(([...shades]) => shades) }] as never
    const colors = chartOptions('line', { palette: 'own-1' }, palettes).colors
    expect(colors?.[0]).toBe('#111111')
    expect(chartOptions('line', { palette: 'own-1' }, []).colors).toEqual(
      chartOptions('line', {}, []).colors,
    )
  })
})
