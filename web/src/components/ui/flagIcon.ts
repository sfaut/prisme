/**
 * Flag of a language as an icon, for the choices of a `UiSelect`: the picture of the `flag.svg` of
 * its folder in `src/locales/`, which takes the size and the classes the select gives its icons.
 */
import { type Component, h } from 'vue'

import { FLAGS } from '@/i18n'

/**
 * Icon that draws the flag of a language.
 *
 * @param code Code of the language.
 */
export function flagIcon(code: string): Component {
  const source = FLAGS[code]
  return { render: () => h('img', { src: source, alt: '', draggable: false }) }
}
