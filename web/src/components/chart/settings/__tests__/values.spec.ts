import { type ChartOptions, settleOptions } from 'abscisse'
import { describe, expect, it } from 'vitest'

import { type Setting, SETTINGS } from '../catalog'
import { KINDS } from '../kinds'
import { chartOptions, valueNamed, withValue } from '../values'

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
      const settled = settleOptions(undefined)
      const made = chartOptions(kind, {}, [])
      const differences = [...SETTINGS.values()]
        .filter(({ option, kinds }) => option !== null && (kinds?.includes(kind) ?? true))
        // The hole is what makes a donut of a pie.
        .filter(({ name }) => name !== 'pie.hole')
        .filter(({ name }) => {
          const [own, library] = [at(made, name), at(settled, name)]
          return JSON.stringify(own || null) !== JSON.stringify(library || null)
        })
        .map(({ name }) => name)
      expect(differences).toEqual([])
    },
  )

  it.each(KINDS.map(({ value }) => value))('gives options accepted for the kind %s', (kind) => {
    expect(() => settleOptions(chartOptions(kind, {}, []))).not.toThrow()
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
          settleOptions(chartOptions(kinds?.[0] ?? 'lines', { [name]: value }, []))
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
    const values = { areaOpacity: 40, 'line.width': 3 }
    const lines: ChartOptions = chartOptions('lines', values, [])
    expect(lines.areaOpacity).toBe(0.4)
    expect(lines.line?.width).toBe(3)
    expect(chartOptions('pie', values, []).line).toBeUndefined()
  })

  it('makes a hole in a donut alone', () => {
    expect(chartOptions('pie', { 'pie.hole': 50 }, []).pie?.hole).toBeFalsy()
    expect(chartOptions('donut', { 'pie.hole': 50 }, []).pie?.hole).toBe(0.5)
  })

  it('draws with the palette of the user, the default one once it is deleted', () => {
    const own = { id: 'own-1', name: 'A', colors: [['#111111', '#222222', '#333333']] } as const
    const palettes = [{ ...own, colors: own.colors.map(([...shades]) => shades) }] as never
    const colors = chartOptions('lines', { palette: 'own-1' }, palettes).colors
    expect(colors?.[0]).toBe('#111111')
    expect(chartOptions('lines', { palette: 'own-1' }, []).colors).toEqual(
      chartOptions('lines', {}, []).colors,
    )
  })
})
