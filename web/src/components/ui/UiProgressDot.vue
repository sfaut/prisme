<!--
  Progress dot of a query, on the left of its tab's label.

  Grey and still before any query (the tab of a new editor), grey and
  pulsing very slowly while the query waits for its turn, blue and
  pulsing while running (slowly) then while receiving the rows (fast), green
  when the result is complete, orange when the user stopped it, red on
  failure.
-->
<script setup lang="ts">
import { useI18n } from 'vue-i18n'

import type { TabProgress } from '@/api/querySession/selectors'

defineProps<{
  /**
   * Progress shown (`tabProgress` for a query).
   */
  progress: TabProgress
}>()

/**
 * Label of each progress, for screen readers.
 */
const { t } = useI18n()

const LABELS = {
  idle: () => t('ui.progress.idle'),
  waiting: () => t('ui.progress.waiting'),
  executing: () => t('ui.progress.executing'),
  loading: () => t('ui.progress.loading'),
  done: () => t('ui.progress.done'),
  stopped: () => t('ui.progress.stopped'),
  error: () => t('ui.progress.error'),
} as const satisfies Record<TabProgress, () => string>
</script>

<template>
  <span class="progress-dot" :class="progress" role="img" :aria-label="LABELS[progress]()" />
</template>

<style scoped>
@reference "@/assets/main.css";

.progress-dot {
  flex: none;
  width: --spacing(3);
  aspect-ratio: 1;
  @apply rounded-full;
}

.idle {
  background: var(--color-fg-faint);
}

.waiting {
  background: var(--color-fg-faint);
  animation: pulse 3s ease-in-out infinite;
}

.executing,
.loading {
  background: var(--color-primary);
  animation: pulse 1.4s ease-in-out infinite;
}

.loading {
  animation-duration: 0.6s;
}

.done {
  background: var(--color-success);
}

.stopped {
  background: var(--color-warning);
}

.error {
  background: var(--color-error);
}

@keyframes pulse {
  0%,
  100% {
    opacity: 1;
    transform: scale(1);
  }

  50% {
    opacity: 0.35;
    transform: scale(0.7);
  }
}
</style>
