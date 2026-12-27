<!--
  Control of a setting of the charts, after its type in the catalog
  (`settings/catalog.ts`): switch, list, boxes, number with its unit, color,
  currency. The palette has its own place (`ChartPalettePicker`).
-->
<script setup lang="ts">
import type { Shades } from 'abscisse/palette'
import { computed, type PropType } from 'vue'
import { useI18n } from 'vue-i18n'

import type { ChartValue } from '@/api/generated/ChartValue'
import UiColorPicker from '@/components/ui/UiColorPicker.vue'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiSwitch from '@/components/ui/UiSwitch.vue'

import { currencyChoices } from './currencies'
import type { Setting } from './settings/catalog'

const props = defineProps<{
  /**
   * Setting changed.
   */
  setting: Setting
  /**
   * Id of the control, which the label points to.
   */
  id: string
  /**
   * Palette in use, offered for a color.
   */
  palette: readonly Shades[]
}>()

/**
 * Value of the setting. The types are given in this order, as Vue reads an empty text as `true`
 * where a boolean comes before a text.
 */
const model = defineModel<ChartValue>({
  required: true,
  type: [String, Number, Boolean, Array] as PropType<ChartValue>,
})

const { locale } = useI18n()

/**
 * Choices of a list, with their text.
 */
const items = computed(() => {
  const { control } = props.setting
  if (control.type === 'currency') {
    return currencyChoices(locale.value)
  }
  return 'choices' in control
    ? control.choices.map(([value, label]) => ({ value, label: label() }))
    : []
})

/**
 * Ticks a box of a setting with several choices, which keep their order.
 *
 * @param choice Choice of the box.
 * @param event Change of the box.
 */
function tick(choice: string, event: Event): void {
  const chosen = new Set(model.value as string[])
  if ((event.target as HTMLInputElement).checked) {
    chosen.add(choice)
  } else {
    chosen.delete(choice)
  }
  model.value = items.value.map(({ value }) => value).filter((value) => chosen.has(value))
}
</script>

<template>
  <ui-switch v-if="setting.control.type === 'switch'" :id v-model="model as boolean" />
  <template v-else-if="setting.control.type === 'number'">
    <ui-input
      :id
      v-model="model as number"
      type="number"
      :min="setting.control.min"
      :max="setting.control.max"
      required
      class="w-27"
    />
    <span class="w-23 text-fg-secondary">{{ setting.control.unit?.() }}</span>
  </template>
  <span v-else-if="setting.control.type === 'several'" class="flex items-center gap-4">
    <label v-for="item in items" :key="item.value" class="flex items-center gap-2">
      <input
        type="checkbox"
        class="size-5 accent-primary"
        :checked="(model as string[]).includes(item.value)"
        @change="tick(item.value, $event)"
      />
      {{ item.label }}
    </label>
  </span>
  <ui-color-picker
    v-else-if="setting.control.type === 'color'"
    :id
    v-model="model as string"
    :label="setting.label()"
    automatic="var(--color-fg-strong)"
    :palette
    class="w-53"
  />
  <ui-select v-else :id v-model="model as string" :items :label="setting.label()" class="w-53" />
</template>
