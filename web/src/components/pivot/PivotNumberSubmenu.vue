<!--
  Field of a number in a submenu: the value of the periods of a level that hold
  no row (`pivotPrecisionMenu.ts`), a setting of its classes
  (`pivotClassesMenu.ts`). What is typed applies at Enter, on leaving
  the field and when the submenu closes, except by Escape, which forgets it
  (`useSubmenuDrafts`); a text refused shows why and changes nothing.
-->
<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { isPlainNumber } from './config/classes'
import { useSubmenuDrafts } from '@/components/ui/submenuDrafts'
import UiInput from '@/components/ui/UiInput.vue'

const {
  label,
  number,
  placeholder = '0',
  optional = false,
  refusal,
} = defineProps<{
  /**
   * Name of the field, read by screen readers.
   */
  label: string
  /**
   * Number, as it was typed; absent for none yet.
   */
  number?: string
  /**
   * Number shown as an example in an empty field. Default: 0.
   */
  placeholder?: string
  /**
   * Can the number be left out? An empty field then gives an empty text.
   */
  optional?: boolean
  /**
   * Says why a text is refused, `undefined` when it is accepted. Default: any number.
   */
  refusal?: (text: string) => string | undefined
}>()

const emit = defineEmits<{
  /**
   * The user gives another number.
   */
  change: [number: string]
}>()

const { t } = useI18n()

/**
 * Text being typed.
 */
const draft = ref(number ?? '')

/**
 * Text last confirmed, which the refusal reads: the field does not complain during the typing.
 */
const confirmed = ref(draft.value)

watch(
  () => number,
  (given) => {
    draft.value = given ?? ''
    confirmed.value = draft.value
  },
)

/**
 * Says why a text is refused, `undefined` when it is accepted.
 *
 * @param text Text.
 */
function refusalOf(text: string): string | undefined {
  if (refusal !== undefined) {
    return refusal(text)
  }
  return isPlainNumber(text) ? undefined : t('pivot.form.number')
}

/**
 * Why the text confirmed is refused, `undefined` when it is not.
 */
const refused = computed(() => (confirmed.value === '' ? undefined : refusalOf(confirmed.value)))

const { confirm, onKeydown } = useSubmenuDrafts(() => {
  draft.value = draft.value.trim()
  confirmed.value = draft.value
  const accepted = draft.value === '' ? optional : refusalOf(draft.value) === undefined
  if (accepted && draft.value !== (number ?? '')) {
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
      :aria-invalid="refused !== undefined"
      :placeholder="placeholder"
      @blur="confirm"
      @keydown.enter.prevent="confirm"
    />
    <p v-if="refused" role="alert" class="text-sm text-error">{{ refused }}</p>
  </div>
</template>
