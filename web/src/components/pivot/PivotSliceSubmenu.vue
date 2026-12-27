<!--
  Free slice of the dates of an element (`pivotPrecisionMenu.ts`): a number of
  units, 15 minutes. The unit applies as it is chosen, the number at Enter, on
  leaving its field and when the submenu closes, except by Escape, which
  forgets it (`useSubmenuDrafts`). Without a number, or with one refused, whose
  reason shows, nothing changes.
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { formatNumber } from '@/utils/format'

import { unitName } from './config/precisions'
import { type DateSlice, type DateUnit, largestSlice } from './config/slices'
import { useSubmenuDrafts } from '@/components/ui/submenuDrafts'
import UiInput from '@/components/ui/UiInput.vue'
import UiSelect from '@/components/ui/UiSelect.vue'

const props = defineProps<{
  /**
   * Slice of the element, `null` for another precision.
   */
  slice: DateSlice | null
  /**
   * Units offered, from the longest.
   */
  units: readonly DateUnit[]
}>()

const emit = defineEmits<{
  /**
   * The user gives another slice.
   */
  change: [slice: DateSlice]
}>()

/**
 * Unit chosen: that of the slice, otherwise the finest one of the usual ones offered.
 */
const unit = ref<DateUnit>(
  props.slice?.unit ?? (['minute', 'date'] as const).find((one) => props.units.includes(one))!,
)

/**
 * Number being typed.
 */
const draft = ref(props.slice === null ? '' : String(props.slice.every))

/**
 * Number last confirmed, which the refusal reads: the field does not complain during the typing.
 */
const confirmed = ref(draft.value)

watch(
  () => props.slice,
  (slice) => {
    if (slice !== null) {
      unit.value = slice.unit
      draft.value = String(slice.every)
      confirmed.value = draft.value
    }
  },
)

/**
 * Units offered, named in the plural.
 */
const items = computed(() => props.units.map((value) => ({ value, label: unitName(value, 2) })))

/**
 * Is a text a number of units a slice can hold?
 *
 * @param text Text.
 */
function isLength(text: string): boolean {
  return /^\d+$/.test(text) && Number(text) >= 1 && Number(text) <= largestSlice(unit.value)
}

/**
 * Is the number confirmed refused?
 */
const refused = computed(() => confirmed.value !== '' && !isLength(confirmed.value))

const { confirm, onKeydown } = useSubmenuDrafts(() => {
  draft.value = draft.value.trim()
  confirmed.value = draft.value
  const every = Number(draft.value)
  const changed = every !== props.slice?.every || unit.value !== props.slice?.unit
  if (isLength(draft.value) && changed) {
    emit('change', { every, unit: unit.value })
  }
})

/**
 * Applies the unit chosen.
 *
 * @param chosen Unit.
 */
function chooseUnit(chosen: DateUnit | undefined): void {
  unit.value = chosen ?? unit.value
  confirm()
}
</script>

<template>
  <div class="flex w-64 flex-col gap-2" @keydown="onKeydown">
    <div class="flex gap-3">
      <div class="flex w-24">
        <ui-input
          v-model="draft"
          inputmode="numeric"
          :aria-label="$t('pivot.slice.number')"
          :aria-invalid="refused"
          placeholder="15"
          @blur="confirm"
          @keydown.enter.prevent="confirm"
        />
      </div>
      <ui-select
        :model-value="unit"
        :items="items"
        :label="$t('pivot.slice.unit')"
        class="min-w-0 flex-1"
        @update:model-value="chooseUnit"
      />
    </div>
    <p v-if="refused" role="alert" class="text-sm text-error">
      {{ $t('pivot.slice.refusal', { largest: formatNumber(largestSlice(unit)) }) }}
    </p>
  </div>
</template>
