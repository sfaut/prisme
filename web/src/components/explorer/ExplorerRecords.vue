<!--
  Selected rows of the data explorer, as text: each row with its number in
  the grid in a gutter drawn as that of the grid, then its selected cells, one paragraph per cell
  under the name of its column, the line breaks of the values kept and NULL
  marked as in the grid, the names of the columns in bold.

  - Long values: a value is cut at six lines at the width of the panel; a
    "Voir plus" button shows it whole, "Voir moins" cuts it again.
  - Many rows: they are drawn a page after the other, as the list scrolls
    down to its end.
-->
<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, reactive, ref, useTemplateRef, watch } from 'vue'

import type { DataRecord } from './dataRecords'
import { NULL_TEXT } from '@/components/result/resultGrid'

const props = defineProps<{
  /**
   * Selected rows, from top to bottom.
   */
  records: DataRecord[]
}>()

/**
 * Number of rows drawn at once, then added as the list scrolls.
 */
const PAGE = 100

const scroller = useTemplateRef<HTMLDivElement>('scroller')

/**
 * Number of rows drawn.
 */
const count = ref(PAGE)

/**
 * Rows drawn.
 */
const shown = computed(() => props.records.slice(0, count.value))

/**
 * Digits of the largest row number, for the width of the gutter, as in the
 * grid.
 */
const rowDigits = computed(() => String(props.records.at(-1)?.row ?? 0).length)

/**
 * Values shown whole, by key (`fieldKey`).
 */
const expanded = reactive(new Set<string>())

/**
 * Values longer than six lines at the width of the panel, by key.
 */
const long = reactive(new Set<string>())

/**
 * Key of a value: its row and the place of its cell in the row.
 *
 * @param record Row of the value.
 * @param index Place of its cell in the row.
 */
function fieldKey(record: DataRecord, index: number): string {
  return `${record.row}:${index}`
}

/**
 * Shows a value whole, or cuts it again.
 *
 * @param key Key of the value.
 */
function toggle(key: string): void {
  if (expanded.has(key)) {
    expanded.delete(key)
  } else {
    expanded.add(key)
  }
}

/**
 * Notes whether each cut value goes past its six lines; a value shown whole
 * keeps what was noted.
 */
const sizes = new ResizeObserver((entries) => {
  for (const entry of entries) {
    const paragraph = entry.target as HTMLElement
    const key = paragraph.dataset.key!
    if (!expanded.has(key)) {
      if (paragraph.scrollHeight > paragraph.clientHeight) {
        long.add(key)
      } else {
        long.delete(key)
      }
    }
  }
})

/**
 * Paragraphs observed, by key.
 */
const paragraphs = new Map<string, Element>()

/**
 * Observes the paragraph of a value while it is drawn.
 *
 * @param key Key of the value.
 * @param element Its paragraph, `null` once removed.
 */
function observe(key: string, element: Element | null): void {
  const previous = paragraphs.get(key)
  if (previous === element) {
    return
  }
  if (previous !== undefined) {
    sizes.unobserve(previous)
    paragraphs.delete(key)
  }
  if (element !== null) {
    sizes.observe(element)
    paragraphs.set(key, element)
  }
}

/**
 * Draws one more page of rows when the list is scrolled near its end, or
 * does not fill its height.
 */
function fill(): void {
  const element = scroller.value
  if (element === null || count.value >= props.records.length) {
    return
  }
  if (element.scrollTop + 2 * element.clientHeight >= element.scrollHeight) {
    count.value += PAGE
  }
}

// New rows: the list starts again at its top, its values cut.
watch(
  () => props.records,
  () => {
    count.value = PAGE
    expanded.clear()
    long.clear()
    scroller.value?.scrollTo({ top: 0 })
  },
)

// Once drawn, a page that leaves the list short calls for the next one.
watch([count, () => props.records], () => void nextTick(fill), { immediate: true })

onBeforeUnmount(() => sizes.disconnect())
</script>

<template>
  <div
    ref="scroller"
    class="data-records"
    :style="{ '--row-digits': rowDigits }"
    @scroll.passive="fill"
  >
    <section
      v-for="record in shown"
      :key="record.row"
      class="data-record"
      :aria-label="$t('explorer.record.row', { row: record.row })"
    >
      <span class="data-record-row" aria-hidden="true">{{ record.row }}</span>
      <dl class="data-record-fields">
        <template v-for="(field, index) in record.fields" :key="index">
          <dt class="data-record-column">{{ field.column }}</dt>
          <dd class="data-record-value">
            <span v-if="field.value === null" class="data-record-null">{{ NULL_TEXT }}</span>
            <template v-else>
              <p
                :ref="(element) => observe(fieldKey(record, index), element as Element | null)"
                :data-key="fieldKey(record, index)"
                :class="['data-record-text', { cut: !expanded.has(fieldKey(record, index)) }]"
                v-text="field.value"
              />
              <button
                v-if="long.has(fieldKey(record, index))"
                type="button"
                class="data-record-more"
                :aria-expanded="expanded.has(fieldKey(record, index))"
                @click="toggle(fieldKey(record, index))"
              >
                {{
                  expanded.has(fieldKey(record, index))
                    ? $t('explorer.record.less')
                    : $t('explorer.record.more')
                }}
              </button>
            </template>
          </dd>
        </template>
      </dl>
    </section>
  </div>
</template>

<style scoped>
@reference "@/assets/main.css";

.data-records {
  flex: 1;
  min-block-size: 0;
  overflow: auto;
  border: var(--line-width) solid var(--color-line);
  border-radius: var(--radius-control);
}

.data-record {
  display: flex;
  border-block-end: var(--line-width) solid var(--color-line);
}

/* Row number, as in the gutter of the grid (`ResultGrid.vue`): code font, its
   size, one unit on each side, on the right, on the raised background, as
   wide as the largest number and room for `--gutter-digits` digits at
   least. The band runs down the whole row; its number stands on the line of
   the first value. */
.data-record-row {
  flex: none;
  box-sizing: border-box;
  inline-size: calc(
    max(var(--gutter-digits), var(--row-digits)) * 1ch + --spacing(3) + var(--line-width)
  );
  padding-block: --spacing(3);
  padding-inline: --spacing(1);
  border-inline-end: var(--line-width) solid var(--color-line);
  background: var(--color-surface-raised);
  color: var(--color-fg-faint);
  font-family: var(--font-mono);
  font-size: var(--gutter-font-size);
  line-height: calc(var(--text-base) * var(--text-base--line-height));
  text-align: end;
}

.data-record-fields {
  display: grid;
  flex: 1;
  grid-template-columns: max-content minmax(0, 1fr);
  gap: --spacing(2) --spacing(4);
  min-inline-size: 0;
  padding-block: --spacing(3);
  padding-inline: --spacing(3) --spacing(4);
}

/* Name of a column, in bold as in the headers of the grid. */
.data-record-column {
  color: var(--color-fg-secondary);
  font-size: var(--text-sm);
  font-weight: var(--font-weight-semibold);
}

.data-record-value {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: --spacing(1);
  min-inline-size: 0;
}

.data-record-text {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

/* A long value is cut at six lines, until "Voir plus" shows it whole. */
.data-record-text.cut {
  line-clamp: 6;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 6;
  overflow: hidden;
}

/* NULL, as in the grid: in small capitals, more discreet than a value. */
.data-record-null {
  color: var(--color-fg-faint);
  font-style: italic;
  font-variant-caps: all-small-caps;
}

.data-record-more {
  color: var(--color-primary);
  font-size: var(--text-sm);
  font-weight: var(--font-weight-semibold);
  cursor: pointer;
}

.data-record-more:hover {
  color: var(--color-primary-hover);
}
</style>
