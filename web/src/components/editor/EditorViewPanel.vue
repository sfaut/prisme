<!--
  Panel of the view of an editor (`EditorView`): the editor, the results or
  the Pivoteur, stacked from top to bottom. Open or closed (`v-model:open`),
  closed down to nothing, it keeps the height the user gave it
  (`v-model:size`), and the browser holds it open to its smallest height.
  Its content is a column.
-->
<script setup lang="ts">
import SplitPanel from '@/components/split/SplitPanel.vue'

defineProps<{
  /**
   * Id of the panel, unique to the editor: the line that resizes it names it.
   */
  id: string
  /**
   * Does the panel fill the height the others leave?
   */
  fill: boolean
  /**
   * Smallest height of the open panel, a theme variable.
   */
  minSize: string
}>()

/**
 * Is the panel open?
 */
const open = defineModel<boolean>('open', { required: true })

/**
 * Height kept, in CSS pixels; `null`: a share of the room.
 */
const size = defineModel<number | null>('size', { default: null })
</script>

<template>
  <split-panel
    :id="id"
    v-model:size="size"
    :folded="!open"
    :fill="fill"
    :min-size="minSize"
    hold-min-size
    folded-size="0px"
    class="flex flex-col"
    @update:folded="open = !$event"
  >
    <slot />
  </split-panel>
</template>
