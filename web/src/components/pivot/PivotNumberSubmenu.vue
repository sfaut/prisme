<!--
  Field of a number in a submenu: the value of the periods of a level that hold
  no row (`pivotPrecisionMenu.ts`). What is typed applies at Enter, on leaving
  the field and when the submenu closes, except by Escape, which forgets it
  (`useSubmenuDrafts`); a text refused shows why and changes nothing.
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'

import { useSubmenuDrafts } from '@/components/ui/submenuDrafts'
import UiInput from '@/components/ui/UiInput.vue'

const props = defineProps<{
  /**
   * Name of the field, read by screen readers.
   */
  label: string
  /**
   * Number, as it was typed; absent for none yet.
   */
  number?: string
}>()

const emit = defineEmits<{
  /**
   * The user gives another number.
   */
  change: [number: string]
}>()

/**
 * Text being typed.
 */
const draft = ref(props.number ?? '')

/**
 * Text last confirmed, which the refusal reads: the field does not complain during the typing.
 */
const confirmed = ref(draft.value)

watch(
  () => props.number,
  (number) => {
    draft.value = number ?? ''
    confirmed.value = draft.value
  },
)

/**
 * Is a text a number the engine reads exactly, of 38 digits at most?
 *
 * @param text Text.
 */
function isNumber(text: string): boolean {
  return /^-?\d+(\.\d+)?$/.test(text) && text.replace(/\D/g, '').length <= 38
}

/**
 * Is the text confirmed refused?
 */
const refused = computed(() => confirmed.value !== '' && !isNumber(confirmed.value))

const { confirm, onKeydown } = useSubmenuDrafts(() => {
  draft.value = draft.value.trim()
  confirmed.value = draft.value
  if (isNumber(draft.value) && draft.value !== props.number) {
    emit('change', draft.value)
  }
})
</script>

<template>
  <div class="flex w-64 flex-col gap-2" @keydown="onKeydown">
    <ui-input
      v-model="draft"
      inputmode="decimal"
      :aria-label="label"
      :aria-invalid="refused"
      placeholder="0"
      @blur="confirm"
      @keydown.enter.prevent="confirm"
    />
    <p v-if="refused" role="alert" class="text-sm text-error">{{ $t('pivot.form.number') }}</p>
  </div>
</template>
