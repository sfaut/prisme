<!--
  Choice of the palette, every one in sight with its colors, by origin: those
  of the user, those of Prisme, the known ones. A palette of the user can be
  changed or deleted; any other is the start of a new one.
-->
<script setup lang="ts">
import { Copy, Dices, Pencil, Plus, Trash2 } from '@lucide/vue'
import { RadioGroupItem, RadioGroupRoot } from 'reka-ui'
import { computed } from 'vue'

import type { ChartPalette } from '@/api/generated/ChartPalette'
import UiButton from '@/components/ui/UiButton.vue'

import { paletteGroups } from './settings/palettes'

const props = defineProps<{
  /**
   * Palettes of the user.
   */
  own: readonly ChartPalette[]
}>()

const emit = defineEmits<{
  /**
   * Make a palette from one color.
   */
  create: []
  /**
   * Make a palette from colors drawn at random.
   */
  random: []
  /**
   * Make a palette from another.
   */
  copy: [id: string]
  /**
   * Change a palette of the user.
   */
  edit: [id: string]
  /**
   * Delete a palette of the user.
   */
  delete: [id: string]
}>()

/**
 * Identifier of the palette in use.
 */
const model = defineModel<string>({ required: true })

/**
 * Palettes offered, by origin.
 */
const groups = computed(() => paletteGroups(props.own))
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex flex-wrap gap-2">
      <ui-button :label="$t('chart.palette.create')" :icon="Plus" @click="emit('create')" />
      <ui-button :label="$t('chart.palette.random')" :icon="Dices" @click="emit('random')" />
    </div>
    <radio-group-root
      v-model="model"
      class="flex flex-col gap-4"
      :aria-label="$t('chart.setting.palette')"
    >
      <section
        v-for="group in groups"
        :key="group.id"
        class="flex flex-col gap-1"
        :aria-label="group.label"
      >
        <h5 class="text-sm font-medium text-fg-secondary">{{ group.label }}</h5>
        <div class="grid grid-cols-2 gap-1">
          <div
            v-for="palette in group.palettes"
            :key="palette.id"
            class="flex min-w-0 items-center gap-1 rounded-control pe-1 hover:bg-surface-sunken has-data-[state=checked]:bg-primary/15"
          >
            <radio-group-item
              :value="palette.id"
              :aria-label="palette.name"
              class="flex min-w-0 flex-1 cursor-pointer flex-col gap-2 rounded-control p-2 text-start text-base text-fg data-[state=checked]:font-medium data-[state=checked]:text-fg-strong"
            >
              <span class="max-w-full wrap-anywhere">{{ palette.name }}</span>
              <span class="flex flex-wrap gap-1" aria-hidden="true">
                <span
                  v-for="(shades, rank) in palette.colors"
                  :key="rank"
                  class="size-4 rounded-full"
                  :style="{ backgroundColor: shades[0] }"
                />
              </span>
            </radio-group-item>
            <template v-if="group.id === 'own'">
              <ui-button
                :icon="Pencil"
                variant="ghost"
                small
                :aria-label="$t('chart.palette.edit', { name: palette.name })"
                @click="emit('edit', palette.id)"
              />
              <ui-button
                :icon="Trash2"
                variant="ghost"
                small
                :aria-label="$t('chart.palette.delete', { name: palette.name })"
                @click="emit('delete', palette.id)"
              />
            </template>
            <ui-button
              v-else
              :icon="Copy"
              variant="ghost"
              small
              :aria-label="$t('chart.palette.copy', { name: palette.name })"
              @click="emit('copy', palette.id)"
            />
          </div>
        </div>
      </section>
    </radio-group-root>
  </div>
</template>
