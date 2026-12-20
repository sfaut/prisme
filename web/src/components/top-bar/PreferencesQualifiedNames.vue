<!--
  Statements that must name the database of their object, in the preferences
  (`PreferencesDialog`): one check box per kind of `DROP` and `TRUNCATE`.
  Checked, Prisme refuses the statement when it names an object without its
  database (`DROP TABLE orders`), which the session's current database would
  resolve unseen; the object named with its database (`DROP TABLE shop.orders`)
  goes through. The temporary tables are exempt.
-->
<script setup lang="ts">
import type { QualifiedKind } from '@/api/generated/QualifiedKind'
import { QUALIFIED_KIND_STATEMENTS } from '@/api/qualifiedNames'

/**
 * Kinds of statement that must name their database.
 */
const model = defineModel<QualifiedKind[]>({ required: true })

/**
 * Kinds in the order of the settings.
 */
const KINDS = Object.keys(QUALIFIED_KIND_STATEMENTS) as QualifiedKind[]
</script>

<template>
  <fieldset
    class="flex flex-wrap gap-2"
    :aria-label="$t('top-bar.preferences.row.qualified.label')"
  >
    <label
      v-for="kind in KINDS"
      :key="kind"
      class="flex h-8 min-w-0 items-center gap-2 rounded-control border border-line px-2 font-mono text-fg-strong has-checked:border-primary/40 has-checked:bg-primary/10"
    >
      <input
        v-model="model"
        type="checkbox"
        :value="kind"
        :aria-label="$t('top-bar.qualified.kind', { statement: QUALIFIED_KIND_STATEMENTS[kind] })"
        class="size-5 shrink-0 accent-primary"
      />
      {{ QUALIFIED_KIND_STATEMENTS[kind] }}
    </label>
  </fieldset>
</template>
