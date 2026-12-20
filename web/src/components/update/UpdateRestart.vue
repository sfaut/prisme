<!--
  Veil over the page while Prisme restarts on another version, in this browser
  tab as in the others: the installation was started from one tab, the server
  goes away for a few seconds, and every tab shows the same message instead of
  failing requests. The store (`stores/update.ts`) tries the server every second
  and reloads the page, to load the interface of the new version, as soon as it
  answers.
-->
<script setup lang="ts">
import { LoaderCircle } from '@lucide/vue'

import { useUpdateStore } from '@/stores/update'

const update = useUpdateStore()
</script>

<template>
  <div
    v-if="update.restarting"
    class="fixed inset-0 z-50 flex items-center justify-center bg-overlay"
    role="alert"
  >
    <div
      class="flex items-center gap-3 rounded-overlay border border-line bg-surface px-6 py-4 text-lg text-fg-strong shadow-xl"
    >
      <loader-circle class="size-5 animate-spin text-primary" aria-hidden="true" />
      {{ $t('update.restart.message') }}
    </div>
  </div>
</template>
