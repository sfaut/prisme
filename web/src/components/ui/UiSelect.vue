<!--
  List of choices, on Reka UI's `Select` (keyboard, positioning of the list,
  accessibility). Each choice has a label, a value and, when needed, a Lucide
  icon, repeated in the button for the current choice; an inactive choice can say
  why in its tooltip. What the slot `after` draws for a choice follows its label,
  in the list and in the button. The list is a grid whose columns its choices
  share: check mark of the current one, label (bold for the current one), slot, each
  aligned, the slot at the end of the line. The attributes (`class`...) go to the button: Reka UI's
  `SelectRoot` draws no element of its own, and would drop them.
-->
<script setup lang="ts" generic="T extends string | number">
import { Check, ChevronDown } from '@lucide/vue'
import {
  SelectContent,
  SelectIcon,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectPortal,
  SelectRoot,
  SelectTrigger,
  SelectViewport,
} from 'reka-ui'
import { type Component, computed } from 'vue'

import { cssPixels } from '@/utils/cssLength'

import { type Tooltip, vTooltip } from './tooltip'

defineOptions({ inheritAttrs: false })

/**
 * Gap with the trigger, in pixels (`--popup-offset` of the theme).
 *
 * Fixed size: Reka UI's `side-offset` only takes pixels, so this theme
 * length is read once (`docs/guides/DEVELOPER.md`, section "Lengths in
 * pixels").
 */
const OFFSET = cssPixels('--popup-offset', 4)

const props = defineProps<{
  /**
   * Offered choices.
   */
  items: {
    label: string
    value: T
    icon?: Component
    disabled?: boolean
    hint?: string | Tooltip
  }[]
  /**
   * Name of the field, read by screen readers (`aria-label`).
   */
  label: string
  /**
   * Text of the button while no value is chosen.
   */
  placeholder?: string
}>()

defineSlots<{
  /**
   * Follows the label of a choice: a badge...
   */
  after?: (props: { value: T }) => unknown
}>()

/**
 * Chosen value; when absent, the button stays empty.
 */
const model = defineModel<T | undefined>()

/**
 * Current choice, for its label and its icon in the button.
 */
const current = computed(() => props.items.find((item) => item.value === model.value))
</script>

<template>
  <select-root v-model="model">
    <select-trigger
      v-bind="$attrs"
      :aria-label="label"
      class="inline-flex h-8 cursor-pointer items-center gap-3 rounded-control border border-line bg-surface px-3 text-base text-fg-strong hover:bg-surface-sunken"
    >
      <component :is="current.icon" v-if="current?.icon" class="size-5 shrink-0" />
      <span class="min-w-0 flex-1 truncate text-start text-trim">{{
        current?.label ?? placeholder
      }}</span>
      <slot v-if="current" name="after" :value="current.value" />
      <select-icon as-child>
        <ChevronDown class="size-5 shrink-0 text-fg-faint" />
      </select-icon>
    </select-trigger>
    <select-portal>
      <select-content
        position="popper"
        :side-offset="OFFSET"
        class="z-50 max-h-(--reka-select-content-available-height) min-w-(--reka-select-trigger-width) overflow-hidden rounded-overlay border border-line bg-surface p-1 text-base shadow-lg"
      >
        <select-viewport
          class="grid"
          :class="$slots.after ? 'grid-cols-[auto_auto_1fr]' : 'grid-cols-[auto_1fr]'"
        >
          <select-item
            v-for="item in items"
            :key="item.value"
            :value="item.value"
            :disabled="item.disabled"
            class="col-span-full grid h-8 cursor-pointer grid-cols-subgrid items-center gap-3 rounded-control px-3 text-fg select-none data-disabled:cursor-not-allowed data-disabled:opacity-50 data-highlighted:bg-surface-raised data-highlighted:text-fg-strong"
            v-tooltip="item.hint"
          >
            <span class="size-5">
              <select-item-indicator>
                <Check class="size-5 text-primary" />
              </select-item-indicator>
            </span>
            <span class="flex items-center gap-3">
              <component :is="item.icon" v-if="item.icon" class="size-5 shrink-0" />
              <select-item-text
                class="text-trim"
                :class="{ 'font-semibold': item.value === model }"
                >{{ item.label }}</select-item-text
              >
            </span>
            <span v-if="$slots.after" class="flex items-center justify-end">
              <slot name="after" :value="item.value" />
            </span>
          </select-item>
        </select-viewport>
      </select-content>
    </select-portal>
  </select-root>
</template>
