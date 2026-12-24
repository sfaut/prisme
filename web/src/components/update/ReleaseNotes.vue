<!--
  Release notes of a version: the HTML that the server renders from the
  Markdown of a release or of `docs/CHANGELOG.md` (`updater/notes.rs`), the
  one place where the interface inserts HTML it did not write.

  The server's renderer is `markdown` with its default options, which escape the raw HTML of a
  text and take their target from the links of a dangerous protocol, so that what arrives here is
  safe to insert (`docs/roadmaps/UPDATE.md`, decision 9). A link to the web opens in another tab,
  out of the page of Prisme.

  The styles of the elements the renderer produces (titles, lists, code, links) are here: the
  parent only decides the width and the scroll.
-->
<script setup lang="ts">
defineProps<{
  /**
   * HTML of the notes, as the server rendered it.
   */
  html: string
}>()

/**
 * Opens a link of the notes in another tab, so that the page of Prisme, and the work in it,
 * stay where they are.
 *
 * @param event Click in the notes.
 */
function openLinksApart(event: MouseEvent): void {
  const link = (event.target as Element | null)?.closest('a')
  if (link === null || link === undefined) {
    return
  }
  const href = link.getAttribute('href')
  if (href !== null && /^https?:\/\//i.test(href)) {
    event.preventDefault()
    window.open(href, '_blank', 'noopener,noreferrer')
  }
}
</script>

<template>
  <!-- eslint-disable-next-line vue/no-v-html -->
  <div class="release-notes" v-html="html" @click="openLinksApart" />
</template>

<style scoped>
@reference "@/assets/main.css";

.release-notes {
  @apply flex flex-col gap-3 text-base text-fg;
}

.release-notes :deep(h1),
.release-notes :deep(h2),
.release-notes :deep(h3),
.release-notes :deep(h4) {
  @apply text-base font-semibold text-fg-strong;
}

.release-notes :deep(ul),
.release-notes :deep(ol) {
  @apply flex flex-col gap-2 ps-5;
}

.release-notes :deep(ul) {
  list-style: disc;
}

.release-notes :deep(ol) {
  list-style: decimal;
}

.release-notes :deep(p),
.release-notes :deep(li) {
  @apply text-pretty;
}

.release-notes :deep(code) {
  @apply bg-surface-sunken px-1 font-mono text-sm text-fg-strong;
  border-radius: var(--radius-control);
}

.release-notes :deep(a) {
  @apply text-primary underline;
}

.release-notes :deep(a:hover) {
  @apply text-primary-hover;
}

.release-notes :deep(pre) {
  @apply overflow-x-auto bg-surface-sunken p-3;
  border-radius: var(--radius-control);
}
</style>
