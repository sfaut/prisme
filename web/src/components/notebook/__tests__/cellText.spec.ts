import { describe, expect, it } from 'vitest'

import { cellNameRefusal } from '../cellName'
import { renderedHtml } from '../cellRendering'

describe('cellNameRefusal', () => {
  it('refuses the name of another cell, case ignored, and that of a result being received', () => {
    expect(cellNameRefusal('Clients', ['clients'])).toContain('« clients »')
    expect(cellNameRefusal('ventes (Partial) ', [])).toContain('(partial)')
    expect(cellNameRefusal('ventes', ['clients'])).toBeNull()
    expect(cellNameRefusal('ventes(partial)', [])).toBeNull()
  })
})

describe('renderedHtml', () => {
  it('writes the Markdown of GitHub', () => {
    const html = (text: string) => renderedHtml('markdown', text)
    expect(html('**1** H<sub>2</sub>O')).toBe('<p><strong>1</strong> H<sub>2</sub>O</p>\n')
    expect(html('| a |\n|---|\n| 1 |')).toContain('<table>')
    expect(html('| a |\n|--:|\n| 1 |')).toContain('<td align="right">1</td>')
    expect(html('~~a~~ ~b~ c~')).toBe('<p><s>a</s> <s>b</s> c~</p>\n')
    expect(html(':rocket: :)')).toBe('<p>🚀 :)</p>\n')
    expect(html('- [x] a\n- [ ] b').match(/type="checkbox"/g)).toHaveLength(2)
    expect(html('a[^1]\n\n[^1]: Note')).toContain('href="#footnote1"')
    expect(html('`#0969DA`')).toContain('fill="#0969DA"')
    expect(html('`#clients`')).not.toContain('<svg')
    expect(html('a <!-- hidden -->')).not.toContain('hidden')
  })

  it('writes the five alerts, their title in the language of the interface', () => {
    const titles = ['NOTE', 'TIP', 'IMPORTANT', 'WARNING', 'CAUTION'].map((kind) => {
      const host = document.createElement('div')
      host.innerHTML = renderedHtml('markdown', `> [!${kind}]\n> Texte`)
      const alert = host.querySelector(`.markdown-alert-${kind.toLowerCase()}`)!
      expect(alert.querySelector('svg')).not.toBeNull()
      expect(alert.lastElementChild!.textContent).toBe('Texte')
      return alert.querySelector('.markdown-alert-title')!.textContent
    })
    expect(titles).toEqual(['Note', 'Conseil', 'Important', 'Avertissement', 'Attention'])
    expect(renderedHtml('markdown', '> [!OTHER]\n> Texte')).toContain('<blockquote>')
  })

  it('names the headings as GitHub does', () => {
    const ids = (text: string) =>
      [...renderedHtml('markdown', text).matchAll(/ id="([^"]*)"/g)].map((match) => match[1])
    expect(
      ids(
        "# This'll be a _Helpful_ Section About the Greek Letter Θ!\n# Été 2026\n# Links\n# Links",
      ),
    ).toEqual([
      'thisll-be-a-helpful-section-about-the-greek-letter-θ',
      'été-2026',
      'links',
      'links-1',
    ])
  })

  it('removes the scripts and the styles of the HTML written in Markdown', () => {
    const html = renderedHtml(
      'markdown',
      '<style>p{color:red}</style>\n\n<p style="color:red" onclick="x()">a</p>\n\n<script>x()</script>\n\n[b](javascript:x())',
    )
    expect(html).toContain('<p>a</p>')
    expect(html).not.toMatch(/style|onclick|<script|href/)
  })

  it('removes every script of the HTML, and keeps its styles', () => {
    const html = renderedHtml(
      'html',
      '<style>p{color:red}</style><p onclick="x()">a</p><script>x()</script>' +
        '<img src="a" onerror="x()"><a href="javascript:x()">b</a><form action="/x"><i>c</i></form>',
    )
    expect(html).toContain('<style>p{color:red}</style>')
    expect(html).not.toMatch(/script|onclick|onerror|<form/)
    expect(html).toContain('<i>c</i>')
  })

  it('opens the links in a tab of their own, those of the cell apart', () => {
    expect(renderedHtml('markdown', '[a](https://a.fr)')).toContain('target="_blank"')
    expect(renderedHtml('html', '<a href="#b">a</a>')).not.toContain('target')
  })
})
