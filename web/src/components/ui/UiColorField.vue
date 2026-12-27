<!--
  Any color, on Reka UI's `ColorArea` and `ColorSlider`: an area where the
  saturation goes from left to right and the brightness from bottom to top, a
  slider for the hue, and the code of the color (`#217bf4`). The three stay in
  step. The components of Reka UI keep the hue of a gray, which its code
  loses.

  Each part answers to the keyboard: arrows in the area and on the slider. A
  code is taken once it is whole.
-->
<script setup lang="ts">
import {
  ColorAreaArea,
  ColorAreaRoot,
  ColorAreaThumb,
  ColorSliderRoot,
  ColorSliderThumb,
  ColorSliderTrack,
} from 'reka-ui'
import { ref, watch } from 'vue'

import UiInput from './UiInput.vue'

/**
 * Color, `#rrggbb`.
 */
const model = defineModel<string>({ required: true })

/**
 * Code as it is typed, which may not be a color yet.
 */
const code = ref(model.value)

watch(model, (color) => {
  if (color.toLowerCase() !== code.value.toLowerCase()) {
    code.value = color
  }
})

/**
 * Takes a color, written in lowercase as those of the palettes.
 *
 * @param color Color given by an element, or typed.
 */
function take(color: unknown): void {
  if (typeof color === 'string' && /^#[0-9a-f]{6}$/i.test(color)) {
    model.value = color.toLowerCase()
  }
}
</script>

<template>
  <div class="flex flex-col gap-3">
    <color-area-root
      v-slot="{ style }"
      :model-value="model"
      color-space="hsb"
      x-channel="saturation"
      y-channel="brightness"
      class="h-32"
      @update:model-value="take"
    >
      <color-area-area class="relative size-full cursor-crosshair rounded-control" :style="style">
        <color-area-thumb
          class="size-4 rounded-full border-2 border-white shadow-md"
          :style="{ backgroundColor: model }"
          :aria-label="$t('ui.color.saturation')"
        />
      </color-area-area>
    </color-area-root>
    <color-slider-root
      :model-value="model"
      channel="hue"
      color-space="hsb"
      class="relative flex h-4 items-center"
      @update:model-value="take"
    >
      <color-slider-track class="h-3 w-full cursor-pointer rounded-full" />
      <color-slider-thumb
        class="block size-4 cursor-pointer rounded-full border-2 border-white shadow-md"
        :aria-label="$t('ui.color.hue')"
      />
    </color-slider-root>
    <label class="flex items-center gap-3">
      <span
        class="size-8 shrink-0 rounded-control border border-line"
        :style="{ backgroundColor: model }"
        aria-hidden="true"
      />
      <span class="flex-1 text-fg-secondary">{{ $t('ui.color.code') }}</span>
      <ui-input
        v-model="code"
        maxlength="7"
        spellcheck="false"
        class="w-27 font-mono"
        @input="take(($event.target as HTMLInputElement).value)"
        @blur="code = model"
      />
    </label>
  </div>
</template>
