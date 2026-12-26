<!--
  Rendering of a text cell (`cellRendering.ts`), in a shadow tree: the styles
  of the cell reach nothing of the page, nor those of the page the cell. The
  block contains its layout (`contain: layout`) and scrolls by itself, which
  holds the elements in `position: fixed` as well
  (`docs/roadmaps/NOTEBOOK.md`, decision 16).
-->
<script setup lang="ts">
import { onMounted, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import type { CellKind } from '@/api/generated/CellKind'

import styles from './cellRendering.css?inline'
import { renderedHtml } from './cellRendering'

const props = defineProps<{
  /**
   * What the text is: Markdown or HTML.
   */
  kind: CellKind
  /**
   * Text of the cell.
   */
  text: string
}>()

const { locale } = useI18n()

const host = useTemplateRef<HTMLElement>('host')

/**
 * Element of the shadow tree that holds the text, `null` before mounting.
 */
let content: HTMLElement | null = null

/**
 * Draws the text again.
 */
function draw(): void {
  if (content !== null) {
    content.innerHTML = renderedHtml(props.kind, props.text)
  }
}

/**
 * Goes to the part of the cell that a link names (`#part`): the browser
 * looks for it in the page alone, outside the shadow tree. The part is an
 * element with this `id`, or an anchor of this `name`.
 *
 * @param event Click in the text.
 */
function followFragment(event: Event): void {
  const link = event.composedPath().find((item) => item instanceof HTMLAnchorElement)
  const target = link?.getAttribute('href')
  if (target?.startsWith('#')) {
    event.preventDefault()
    const name = CSS.escape(decodeURIComponent(target.slice(1)))
    content?.querySelector(`#${name}, a[name="${name}"]`)?.scrollIntoView()
  }
}

onMounted(() => {
  const root = host.value!.attachShadow({ mode: 'open' })
  const sheet = document.createElement('style')
  sheet.textContent = styles
  content = document.createElement('div')
  content.className = props.kind
  content.addEventListener('click', followFragment)
  root.append(sheet, content)
  draw()
})

// The alerts have their title in the language of the interface.
watch([() => props.text, locale], draw)
</script>

<template>
  <div class="min-w-0 overflow-auto contain-layout">
    <div ref="host" />
  </div>
</template>
