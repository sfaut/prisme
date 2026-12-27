<!--
  Choice of a color: a button that shows it, and a popover (Reka UI's
  `Popover`) with, from the most usual to the freest, the automatic color, the
  colors of the palette in their three shades with the grays, the colors of a
  state (one `RadioGroup`: one stop of Tab, arrows inside), and any color
  (`UiColorField`).

  A color hard to read on a light or on a dark background is told, and stays
  allowed.
-->
<script setup lang="ts">
import { BACKGROUNDS, contrast, LEAST_CONTRAST, type Shades } from 'abscisse/palette'
import {
  Check,
  ChevronDown,
  CircleCheck,
  CircleX,
  TriangleAlert,
  type LucideIcon,
} from '@lucide/vue'
import {
  PopoverContent,
  PopoverPortal,
  PopoverRoot,
  PopoverTrigger,
  RadioGroupItem,
  RadioGroupRoot,
} from 'reka-ui'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

import { cssPixels } from '@/utils/cssLength'

import UiColorField from './UiColorField.vue'
import { GRAYS, STATE_COLORS } from './colors'

defineOptions({ inheritAttrs: false })

/**
 * Gap with the button, in pixels (`--popup-offset` of the theme).
 *
 * Fixed size: Reka UI's `side-offset` only takes pixels, so this theme
 * length is read once (`docs/guides/DEVELOPER.md`, section "Lengths in
 * pixels").
 */
const OFFSET = cssPixels('--popup-offset', 4)

const props = defineProps<{
  /**
   * What the color is for, read by screen readers (`aria-label`).
   */
  label: string
  /**
   * Color that the element has without a choice: a color, or a variable of
   * the theme.
   */
  automatic: string
  /**
   * Colors of the palette, each with its shades.
   */
  palette: readonly Shades[]
}>()

/**
 * Color chosen, `#rrggbb`; empty, the automatic one.
 */
const model = defineModel<string>({ required: true })

const { t } = useI18n()

/**
 * Icon and name of each color of a state.
 */
const STATES: { color: string; icon: LucideIcon; label: () => string }[] = [
  { color: STATE_COLORS.good, icon: CircleCheck, label: () => t('ui.color.good') },
  { color: STATE_COLORS.watch, icon: TriangleAlert, label: () => t('ui.color.watch') },
  { color: STATE_COLORS.bad, icon: CircleX, label: () => t('ui.color.bad') },
]

/**
 * Colors of the grid, a row for each shade from the lightest, a gray at the
 * end of each.
 */
const cells = computed(() =>
  ([1, 0, 2] as const).flatMap((shade, row) => [
    ...props.palette.map((shades, index) => ({
      color: shades[shade],
      label: [
        t('ui.color.main', { rank: index + 1 }),
        t('ui.color.light', { rank: index + 1 }),
        t('ui.color.dark', { rank: index + 1 }),
      ][shade]!,
    })),
    { color: GRAYS[row]!, label: t('ui.color.gray', { rank: row + 1 }) },
  ]),
)

/**
 * Color given to the free choice, which needs one: that chosen, else the
 * first of the palette.
 */
const free = computed({
  get: () => model.value || (props.palette[0]?.[0] ?? '#217bf4'),
  set: (color) => (model.value = color),
})

/**
 * What to know about the color chosen: hard to see on a background.
 */
const warnings = computed(() => {
  if (model.value === '') {
    return []
  }
  return [
    contrast(model.value, BACKGROUNDS.light) < LEAST_CONTRAST ? t('ui.color.weak_light') : '',
    contrast(model.value, BACKGROUNDS.dark) < LEAST_CONTRAST ? t('ui.color.weak_dark') : '',
  ].filter((warning) => warning !== '')
})

/**
 * Value of the automatic color in the group, where a choice cannot be empty.
 */
const AUTOMATIC = 'automatic'

/**
 * Takes the choice of the group.
 *
 * @param choice A color, or `AUTOMATIC`.
 */
function choose(choice: unknown): void {
  model.value = choice === AUTOMATIC ? '' : String(choice)
}
</script>

<template>
  <popover-root>
    <popover-trigger
      v-bind="$attrs"
      :aria-label="label"
      class="inline-flex h-8 cursor-pointer items-center gap-2 rounded-control border border-line bg-surface px-2 text-base text-fg-strong hover:bg-surface-sunken"
    >
      <span
        class="size-4 shrink-0 rounded-full border border-line"
        :style="{ backgroundColor: model || automatic }"
        aria-hidden="true"
      />
      <span class="flex-1 text-start" :class="model ? 'font-mono text-sm' : 'text-fg-secondary'">{{
        model || $t('ui.color.auto')
      }}</span>
      <ChevronDown class="size-5 shrink-0 text-fg-faint" aria-hidden="true" />
    </popover-trigger>
    <popover-portal>
      <popover-content
        align="end"
        :side-offset="OFFSET"
        :collision-padding="OFFSET"
        :aria-label="label"
        class="z-50 flex max-h-(--reka-popover-content-available-height) w-85 flex-col gap-4 overflow-y-auto rounded-overlay border border-line bg-surface p-3 text-base text-fg shadow-lg"
      >
        <radio-group-root
          :model-value="model || AUTOMATIC"
          class="flex flex-col gap-4"
          :aria-label="label"
          @update:model-value="choose"
        >
          <radio-group-item
            :value="AUTOMATIC"
            class="flex h-9 cursor-pointer items-center gap-3 rounded-control px-2 text-fg-strong hover:bg-surface-sunken"
          >
            <span
              class="size-5 rounded-full border border-line"
              :style="{ backgroundColor: automatic }"
              aria-hidden="true"
            />
            <span class="flex-1 text-start">{{ $t('ui.color.automatic') }}</span>
            <Check v-if="model === ''" class="size-5 text-primary" aria-hidden="true" />
          </radio-group-item>
          <div
            class="color-grid grid gap-2"
            :style="{ '--columns': palette.length + 1 }"
            role="group"
            :aria-label="$t('ui.color.palette')"
          >
            <radio-group-item
              v-for="cell in cells"
              :key="cell.label"
              :value="cell.color"
              :aria-label="cell.label"
              class="swatch aspect-square cursor-pointer rounded-control"
              :style="{ backgroundColor: cell.color }"
            />
          </div>
          <div
            class="flex flex-wrap items-center gap-2"
            role="group"
            :aria-label="$t('ui.color.states')"
          >
            <radio-group-item
              v-for="state in STATES"
              :key="state.color"
              :value="state.color"
              class="inline-flex h-7 cursor-pointer items-center gap-2 rounded-control border border-line px-2 text-sm text-fg-strong hover:bg-surface-sunken data-[state=checked]:border-primary data-[state=checked]:bg-primary/15"
            >
              <component
                :is="state.icon"
                class="size-4"
                :style="{ color: state.color }"
                aria-hidden="true"
              />
              {{ state.label() }}
            </radio-group-item>
          </div>
        </radio-group-root>
        <ui-color-field v-model="free" />
        <p
          v-for="warning in warnings"
          :key="warning"
          class="flex items-center gap-2 text-sm text-fg-secondary"
        >
          <TriangleAlert class="size-4 shrink-0 text-warning" aria-hidden="true" />
          {{ warning }}
        </p>
      </popover-content>
    </popover-portal>
  </popover-root>
</template>

<style scoped>
@reference "@/assets/main.css";

/* A column for each color of the palette, and one for the grays. */
.color-grid {
  grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
}

/* The color chosen stands out by a ring apart from the color. */
.swatch[data-state='checked'] {
  outline: var(--focus-width) solid var(--color-fg-strong);
  outline-offset: var(--focus-width);
}
</style>
