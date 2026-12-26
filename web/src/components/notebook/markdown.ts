/**
 * Markdown of the text cells, as GitHub writes it (`docs/roadmaps/NOTEBOOK.md`,
 * decision 44): CommonMark and tables from `markdown-it`, alerts, task lists,
 * footnotes, emojis and anchors of the headings from its extensions; here,
 * the text struck through by one tilde and the sample of a color. The HTML
 * written in it goes through: `cellRendering.ts` cleans the whole.
 */

import { Info, Lightbulb, MessageSquareWarning, OctagonAlert, TriangleAlert } from '@lucide/vue'
import { alert } from '@mdit/plugin-alert'
import { footnote } from '@mdit/plugin-footnote'
import { tasklist } from '@mdit/plugin-tasklist'
import MarkdownIt from 'markdown-it'
import anchor from 'markdown-it-anchor'
import { full as emoji } from 'markdown-it-emoji'
import { type Component, h, render } from 'vue'

import { i18n } from '@/i18n'

const { t } = i18n.global

/**
 * Icon and title of each kind of alert.
 */
export const ALERTS: Record<string, { icon: Component; title: () => string }> = {
  note: { icon: Info, title: () => t('notebook.alert.note') },
  tip: { icon: Lightbulb, title: () => t('notebook.alert.tip') },
  important: { icon: MessageSquareWarning, title: () => t('notebook.alert.important') },
  warning: { icon: TriangleAlert, title: () => t('notebook.alert.warning') },
  caution: { icon: OctagonAlert, title: () => t('notebook.alert.caution') },
}

/**
 * Color that GitHub shows beside its code: `#0969DA`, `rgb(9, 105, 218)`,
 * `hsl(212, 92%, 45%)`.
 */
const COLOR =
  /^(#[\da-f]{6}|rgb\(\d{1,3}, ?\d{1,3}, ?\d{1,3}\)|hsl\(\d{1,3}, ?\d{1,3}%, ?\d{1,3}%\))$/i

/**
 * Anchor of a heading, by the rules of GitHub: in lowercase, its spaces as
 * hyphens, without its punctuation.
 *
 * @param heading Text of the heading.
 */
function slug(heading: string): string {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, '')
    .replaceAll(' ', '-')
}

/**
 * SVG of an icon.
 *
 * @param icon Lucide icon.
 */
function iconHtml(icon: Component): string {
  const host = document.createElement('div')
  render(h(icon, { 'aria-hidden': 'true' }), host)
  return host.innerHTML
}

const markdown = new MarkdownIt({ html: true, linkify: true })
  .use(anchor, { slugify: slug, tabIndex: false })
  // The names alone (`:rocket:`): GitHub leaves `:)` as it is.
  .use(emoji, { shortcuts: {} })
  .use(tasklist)
  .use(footnote)
  .use(alert, {
    titleRenderer: (tokens, index) => {
      const { icon, title } = ALERTS[tokens[index]!.content.toLowerCase()]!
      return `<p class="markdown-alert-title">${iconHtml(icon)}${title()}</p>\n`
    },
  })

// One tilde strikes a text as two do: the rule of `~~` ends the work.
markdown.inline.ruler.before('strikethrough', 'single_tilde', (state, silent) => {
  if (silent || state.src[state.pos] !== '~') {
    return false
  }
  const { length, can_open, can_close } = state.scanDelims(state.pos, true)
  if (length !== 1) {
    return false
  }
  state.push('text', '', 0).content = '~'
  state.delimiters.push({
    marker: 0x7e,
    length: 0,
    token: state.tokens.length - 1,
    end: -1,
    open: can_open,
    close: can_close,
  })
  state.pos += 1
  return true
})

// The alignment of a column (`--:`) in the attribute that GitHub writes: the
// cleaning removes the styles.
markdown.core.ruler.push('column_align', (state) => {
  for (const token of state.tokens) {
    const align = /^text-align:(\w+)$/.exec(String(token.attrGet('style')))
    if (align) {
      token.attrs = [['align', align[1]!]]
    }
  }
})

const inlineCode = markdown.renderer.rules.code_inline!

markdown.renderer.rules.code_inline = (tokens, index, ...rest) => {
  const html = inlineCode(tokens, index, ...rest)
  const color = tokens[index]!.content
  return COLOR.test(color)
    ? html.replace(
        '</code>',
        `<svg class="color" viewBox="0 0 2 2" aria-hidden="true"><circle cx="1" cy="1" r="1" fill="${color}"/></svg></code>`,
      )
    : html
}

/**
 * HTML of a Markdown text, not cleaned yet.
 *
 * @param text Markdown.
 */
export function markdownHtml(text: string): string {
  return markdown.render(text)
}
