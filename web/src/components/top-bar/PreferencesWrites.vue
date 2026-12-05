<!--
  Writes allowed, in the preferences (`PreferencesDialog`): one check box per
  kind of write, in a grid whose columns all have the same width. A row per
  object (data, tables, views...), its name first; each verb keeps its
  column, `CREATE`, `ALTER`, `RENAME`, `DROP`, so that the `DROP` of the
  views lines up with that of the tables, an object without a verb leaving
  its cell empty; a kind of several verbs (`CREATE, ALTER, DROP` of the
  schemas) spans the columns from its first verb to its last. The data come first, with their own verbs (`INSERT`,
  `UPDATE`, `DELETE`, `TRUNCATE`) in the same columns, above a line.

  With `readOnly`, while the sessions are read-only, the check boxes are
  greyed out and inactive, the database refusing their writes; only those
  of `READ_ONLY_KINDS` (`ATTACH`) stay active.

  The settings are the user's, for every connection: each switch stays
  shown, and its tooltip names the engines it concerns ("Pour MySQL et
  MariaDB"), read from the server (`GET /api/engines`).
-->
<script setup lang="ts">
import { onMounted, ref } from 'vue'

import { fetchEngines, flavorsOfWriteKind } from '@/api/engines'
import type { EngineInfo } from '@/api/generated/EngineInfo'
import type { WriteKind } from '@/api/generated/WriteKind'
import {
  READ_ONLY_KINDS,
  WRITE_KIND_GROUPS,
  WRITE_KIND_STATEMENTS,
  type WriteKindGroup,
  writeKindGroupLabel,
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
 * Engines of Prisme, `null` until read: the tooltips then name no engine.
 */
const engines = ref<EngineInfo[] | null>(null)

onMounted(async () => {
  try {
    engines.value = await fetchEngines()
  } catch {
    // Server unreachable: the tooltips name no engine.
  }
})

/**
 * Label of a group, with the engines it concerns when it names them.
 *
 * @param group Group of kinds.
 */
function labelOf(group: WriteKindGroup): string {
  const first = group.kinds[0]?.kind
  const flavors =
    engines.value === null || first === undefined ? null : flavorsOfWriteKind(engines.value, first)
  return writeKindGroupLabel(group, flavors)
}

/**
 * Tooltip of a kind: its statement, its note, the engines it concerns.
 *
 * @param kind Kind of write.
 */
function tooltipOf(kind: WriteKind) {
  const flavors = engines.value === null ? null : flavorsOfWriteKind(engines.value, kind)
  return writeKindTooltip(kind, flavors)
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
 * Span of a kind over the columns of the verbs, by its number of columns: a
 * class written whole, so that Tailwind generates it.
 */
const SPANS = ['', 'col-span-2', 'col-span-3', 'col-span-4']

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
 * Classes of the columns of a kind: that of its verb for an object, from its
 * first verb to its last for a kind of several (`CREATE, ALTER, DROP`), its
 * rank for the data, whose verbs are their own.
 *
 * @param verb Verbs of the kind (`CREATE`, `INSERT`, `CREATE, ALTER, DROP`...).
 * @param rank Rank of the kind in its group.
 */
function columnOf(verb: string, rank: number): string {
  const columns = verb.split(', ').map((one) => VERBS.indexOf(one))
  const first = columns[0] ?? -1
  if (first === -1) {
    return COLUMNS[rank] ?? ''
  }
  const last = columns[columns.length - 1] ?? first
  return `${COLUMNS[first] ?? ''} ${SPANS[last - first] ?? ''}`.trim()
}
</script>

<template>
  <fieldset class="flex flex-col gap-3" aria-label="Écritures autorisées">
    <template v-for="(groups, part) in PARTS" :key="part">
      <div
        class="grid grid-cols-[--spacing(39)_repeat(4,minmax(0,1fr))] items-center gap-2"
        :class="{ 'border-t border-line pt-3': part > 0 }"
      >
        <template v-for="group in groups" :key="group.label">
          <span class="col-start-1 text-fg-secondary">{{ labelOf(group) }}</span>
          <label
            v-for="({ kind, verb }, rank) in group.kinds"
            :key="kind"
            class="flex h-8 min-w-0 items-center gap-2 rounded-control border border-line px-2 font-mono text-fg-strong has-checked:border-primary/40 has-checked:bg-primary/10 has-disabled:opacity-50"
            :class="columnOf(verb, rank)"
            v-tooltip="locked(kind) ? null : tooltipOf(kind)"
          >
            <input
              v-model="model"
              type="checkbox"
              :value="kind"
              :disabled="locked(kind)"
              :aria-label="WRITE_KIND_STATEMENTS[kind]"
              class="size-5 shrink-0 accent-primary"
            />
            {{ verb }}
          </label>
        </template>
      </div>
    </template>
  </fieldset>
</template>
