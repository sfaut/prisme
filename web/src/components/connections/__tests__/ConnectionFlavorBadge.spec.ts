/**
 * Guard on the badges of the flavors, which the compiler cannot see: each
 * flavor of the registry (`FLAVORS`) has its two colors in the theme
 * (`--badge-<flavor>` and `--badge-<flavor>-bg` in `assets/main.css`), each
 * with its light and its dark value, and its rule in
 * `ConnectionFlavorBadge.vue`. A new flavor that forgets one would show an
 * untinted pill (`docs/guides/DEVELOPER.md`, section "Adding an engine").
 */
import { readFileSync } from 'node:fs'

import { describe, expect, it } from 'vitest'

import { FLAVORS } from '@/api/flavors'
import type { Flavor } from '@/api/generated/Flavor'

/**
 * Source of the file at `path`, relative to this test, as written: read
 * from the disk, a stylesheet imported with `?raw` reaching the tests empty.
 *
 * @param path Path of the file.
 */
function source(path: string): string {
  return readFileSync(new URL(path, import.meta.url), 'utf8')
}

/**
 * Theme of the interface.
 */
const theme = source('../../../assets/main.css')

/**
 * Component of the badge.
 */
const badge = source('../ConnectionFlavorBadge.vue')

/**
 * Value of the variable `name` in the theme, `undefined` if it is not
 * declared there.
 *
 * @param name Name of the variable, without its dashes.
 */
function themeValue(name: string): string | undefined {
  return new RegExp(`^\\s*--${name}\\s*:\\s*([^;]+);`, 'm').exec(theme)?.[1]
}

/**
 * Declarations of the rule of `flavor` in the badge, `undefined` if it has
 * none.
 *
 * @param flavor Flavor of the rule.
 */
function badgeRule(flavor: Flavor): string | undefined {
  return new RegExp(`\\[data-flavor='${flavor}'\\]\\s*\\{([^}]*)\\}`).exec(badge)?.[1]
}

describe('ConnectionFlavorBadge', () => {
  const flavors = Object.keys(FLAVORS) as Flavor[]

  it.each(flavors)('gives %s its two colors in the theme, light and dark', (flavor) => {
    for (const name of [`badge-${flavor}`, `badge-${flavor}-bg`]) {
      const value = themeValue(name)
      expect(value, `--${name} in main.css`).toBeDefined()
      // A color of its own, or a shade of the color of the badge, which has both.
      expect(value).toMatch(new RegExp(`light-dark\\(|var\\(--badge-${flavor}\\)`))
    }
  })

  it.each(flavors)('tints the badge of %s with its colors', (flavor) => {
    const rule = badgeRule(flavor)
    expect(rule, `[data-flavor='${flavor}'] in ConnectionFlavorBadge.vue`).toBeDefined()
    expect(rule).toMatch(new RegExp(`background:\\s*var\\(--badge-${flavor}-bg\\);`))
    expect(rule).toMatch(new RegExp(`(?<![-\\w])color:\\s*var\\(--badge-${flavor}\\);`))
  })
})
