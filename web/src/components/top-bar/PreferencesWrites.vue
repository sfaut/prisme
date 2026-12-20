<!--
  Writes allowed, in the preferences (`PreferencesDialog`): one check box per
  kind of write, in a grid whose columns all have the same width. A row per
  object (data, tables, views...), its name first; each verb keeps its
  column, `CREATE`, `ALTER`, `RENAME`, `DROP`, so that the `DROP` of the
  views lines up with that of the tables, an object without a verb leaving
  its cell empty. The data come first, with their own verbs (`INSERT`,
  `UPDATE`, `DELETE`, `TRUNCATE`) in the same columns, above a line. The
  names of the objects name no engine: the tooltips do.

  With `readOnly`, while the sessions are read-only, the check boxes are
  greyed out and inactive, the database refusing their writes; only those
  of `READ_ONLY_KINDS` (`ATTACH`) stay active.

  The settings are the user's, for every connection: each switch stays
  shown, and its tooltip names the statements it covers and the engines it
  concerns ("Pour MySQL et MariaDB"), from the catalog of the server
  (`GET /api/write-kinds`).
-->
<script setup lang="ts">
import { onMounted, ref } from 'vue'

import type { WriteKind } from '@/api/generated/WriteKind'
import type { WriteKindStatement } from '@/api/generated/WriteKindStatement'
import {
  READ_ONLY_KINDS,
  WRITE_KIND_GROUPS,
  type WriteKindGroup,
  fetchWriteKindStatements,
  writeKindStatement,
  writeKindTooltip,
} from '@/api/writeKinds'

import { vTooltip } from '@/components/ui/tooltip'

const props = defineProps<{
  /**
   * Sessions read-only: the check boxes of the writes they refuse are greyed
   * out and inactive.
   */
  readOnly?: boolean
}>()

/**
 * Kinds of write allowed.
 */
const model = defineModel<WriteKind[]>({ required: true })

/**
 * Statements under the switches, `null` until read: the tooltips then give
 * their remark alone.
 */
const catalog = ref<WriteKindStatement[] | null>(null)

onMounted(async () => {
  try {
    catalog.value = await fetchWriteKindStatements()
  } catch {
    // Server unreachable: the tooltips give their remark alone.
  }
})

/**
 * Tooltip of a kind: its statement, its remark, the statements it covers,
 * the engines it concerns.
 *
 * @param kind Kind of write.
 */
function tooltipOf(kind: WriteKind) {
  return writeKindTooltip(kind, catalog.value)
}

/**
 * Verbs of the objects, one column each, in this order.
 */
const VERBS = ['CREATE', 'ALTER', 'RENAME', 'DROP']

/**
 * Column of each verb in the grid, after that of the names: a class written
 * whole, so that Tailwind generates it.
 */
const COLUMNS = ['col-start-2', 'col-start-3', 'col-start-4', 'col-start-5']

/**
 * Parts of the grid, a line between them: the group of the data, then those
 * of the objects. The data come first in the groups of the settings
 * (`WRITE_KIND_GROUPS`, in the order of the server).
 */
const PARTS: WriteKindGroup[][] = [WRITE_KIND_GROUPS.slice(0, 1), WRITE_KIND_GROUPS.slice(1)]

/**
 * Is the check box of a kind greyed out and inactive? While the sessions are
 * read-only, for the kinds they refuse.
 *
 * @param kind Kind of write.
 */
function locked(kind: WriteKind): boolean {
  return props.readOnly && !READ_ONLY_KINDS.includes(kind)
}

/**
 * Kinds of a group with their column, in the order of their columns: that
 * of its verb for an object, its rank for the data and the kinds whose verbs
 * are their own (`INSERT`, `ATTACH`, `CALL`). The grid places its cells in
 * the order of the page: a cell whose column comes before that of the
 * previous one would go to the next row (`CALL` after the `DROP` of the
 * procedures).
 *
 * @param group Group of kinds.
 */
function cellsOf(group: WriteKindGroup): { kind: WriteKind; verb: string; column: string }[] {
  return group.kinds
    .map(({ kind, verb }, rank) => {
      const verbColumn = VERBS.indexOf(verb)
      return { kind, verb, index: verbColumn === -1 ? rank : verbColumn }
    })
    .sort((left, right) => left.index - right.index)
    .map(({ kind, verb, index }) => ({ kind, verb, column: COLUMNS[index] ?? '' }))
}
</script>

<template>
  <fieldset class="flex flex-col gap-3" :aria-label="$t('top-bar.preferences.row.writes.label')">
    <template v-for="(groups, part) in PARTS" :key="part">
      <div
        class="grid grid-cols-[--spacing(39)_repeat(4,minmax(0,1fr))] items-center gap-2"
        :class="{ 'border-t border-line pt-3': part > 0 }"
      >
        <template v-for="group in groups" :key="group.label()">
          <span class="col-start-1 text-fg-secondary">{{ group.label() }}</span>
          <label
            v-for="{ kind, verb, column } in cellsOf(group)"
            :key="kind"
            class="flex h-8 min-w-0 items-center gap-2 rounded-control border border-line px-2 font-mono text-fg-strong has-checked:border-primary/40 has-checked:bg-primary/10 has-disabled:opacity-50"
            :class="column"
            v-tooltip="locked(kind) ? null : tooltipOf(kind)"
          >
            <input
              v-model="model"
              type="checkbox"
              :value="kind"
              :disabled="locked(kind)"
              :aria-label="writeKindStatement(kind)"
              class="size-5 shrink-0 accent-primary"
            />
            {{ verb }}
          </label>
        </template>
      </div>
    </template>
  </fieldset>
</template>
