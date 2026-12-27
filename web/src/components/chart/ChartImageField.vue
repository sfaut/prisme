<!--
  Image that a unit chart repeats: its address, or a file, which is kept in the
  settings of the chart (`settings/markImage.ts`).
-->
<script setup lang="ts">
import { ImageUp, X } from '@lucide/vue'
import { ref, useTemplateRef } from 'vue'

import UiButton from '@/components/ui/UiButton.vue'
import UiInput from '@/components/ui/UiInput.vue'

import { addressOfFile, isFile, isImageAddress } from './settings/markImage'

defineProps<{
  /**
   * Id of the field, which the label points to.
   */
  id: string
}>()

/**
 * Address of the image, empty for none.
 */
const model = defineModel<string>({ required: true })

/**
 * Text typed that is no address yet.
 */
const typed = ref<string | null>(null)

/**
 * Was the last file no image?
 */
const refused = ref(false)

const picker = useTemplateRef<HTMLInputElement>('picker')

/**
 * Takes an address once it reads as one.
 *
 * @param text Text typed.
 */
function type(text: string): void {
  const address = text.trim()
  const known = isImageAddress(address)
  typed.value = known ? null : text
  refused.value = false
  if (known) {
    model.value = address
  }
}

/**
 * Keeps the file chosen.
 */
async function take(): Promise<void> {
  const field = picker.value!
  const file = field.files?.[0]
  // The same file can be chosen again.
  field.value = ''
  if (file === undefined) {
    return
  }
  try {
    model.value = await addressOfFile(file)
    typed.value = null
    refused.value = false
  } catch {
    refused.value = true
  }
}
</script>

<template>
  <div class="flex flex-col gap-1">
    <div class="flex items-center gap-1">
      <template v-if="isFile(model)">
        <img :src="model" :alt="$t('chart.image.kept')" class="size-8 object-contain" />
        <span class="min-w-0 flex-1 text-fg-secondary">{{ $t('chart.image.kept') }}</span>
        <ui-button
          :icon="X"
          variant="ghost"
          :aria-label="$t('chart.image.remove')"
          @click="model = ''"
        />
      </template>
      <ui-input
        v-else
        :id
        :model-value="typed ?? model"
        type="url"
        :placeholder="$t('chart.image.address')"
        :aria-invalid="typed !== null"
        class="min-w-0 flex-1"
        @update:model-value="type(String($event))"
      />
      <ui-button
        :icon="ImageUp"
        :aria-label="$t('chart.image.choose')"
        variant="ghost"
        @click="picker!.click()"
      />
      <input ref="picker" type="file" accept="image/*" hidden @change="take" />
    </div>
    <p v-if="refused" role="alert" class="text-sm text-fg-secondary">
      {{ $t('chart.image.refused') }}
    </p>
  </div>
</template>
