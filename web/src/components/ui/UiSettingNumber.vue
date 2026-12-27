<!--
  Row of a list of settings (`UiSettingList`) whose setting is a number: its
  name and its description on the left, its field and its unit on the right,
  aligned from one row to the next.
-->
<script setup lang="ts">
import UiInput from './UiInput.vue'
import UiSettingRow from './UiSettingRow.vue'

defineProps<{
  /**
   * Id of the field, which the name labels.
   */
  id: string
  /**
   * Name of the setting.
   */
  label: string
  /**
   * What the setting changes, and its bounds, under its name.
   */
  description: string
  /**
   * Unit of the number, after its field.
   */
  unit: string
  /**
   * Lowest and highest values accepted.
   */
  min: number
  max: number
  /**
   * Step between two values; absent, whole numbers.
   */
  step?: number
}>()

/**
 * Value of the setting.
 */
const model = defineModel<number>({ required: true })
</script>

<template>
  <ui-setting-row :label :description :for="id">
    <ui-input :id v-model="model" type="number" :min :max :step required class="w-27" />
    <span class="w-18 text-fg-secondary">{{ unit }}</span>
  </ui-setting-row>
</template>
