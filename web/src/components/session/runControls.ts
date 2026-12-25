/**
 * Run and stop of the queries of a session, from the buttons that start
 * them: while queries run, the button that started them stops them, and the
 * others wait. Shared by the documents that run queries: the editor, whose
 * buttons are "Exécuter", "Exécuter précisément" and "Exécuter tout", and the
 * notebook.
 */

import { type Ref, computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import type { useQuerySession } from '@/api/querySession'
import type { QueryTab, RunTarget } from '@/api/querySession/state'
import type { Tooltip } from '@/components/ui/tooltip'

/**
 * What the controls need of a query session.
 */
type RunSession = Pick<ReturnType<typeof useQuerySession>, 'run' | 'refresh'> & {
  state: Pick<ReturnType<typeof useQuerySession>['state'], 'status'>
}

/**
 * Controls of the runs of a session.
 *
 * @param session Query session.
 * @param main
 *     Button that a run started elsewhere counts as launched by (a refreshed
 *     tab, a batch found again after a reload).
 */
export function useRunControls<Launcher extends string>(session: RunSession, main: Launcher) {
  const { t } = useI18n()

  /**
   * Button that started the running queries. It changes only when a run
   * really starts: a request while queries run is ignored.
   */
  const launcher = ref(main) as Ref<Launcher>

  /**
   * Do queries run?
   */
  const running = computed(() => session.state.status === 'running')

  /**
   * Can a run start? On a closed session too: it opens again first.
   */
  const canRun = computed(
    () => session.state.status === 'ready' || session.state.status === 'closed',
  )

  /**
   * Tooltip of the run buttons while queries run: a click stops them.
   */
  const stopTip = computed((): Tooltip => ({
    title: t('editor.stop.title'),
    description: t('editor.stop.description'),
  }))

  /**
   * Is this button a stop button, the queries it started running?
   *
   * @param button Button of the runs.
   */
  function stops(button: Launcher): boolean {
    return running.value && launcher.value === button
  }

  /**
   * Starts a run, and notes the button that launched it.
   *
   * @param button Button that launches the run.
   * @param text Text that holds the queries.
   * @param target Cursor or selection of the run.
   */
  function launch(button: Launcher, text: string, target: RunTarget): void {
    launcher.value = button
    session.run(text, target)
  }

  /**
   * Refreshes a tab. While a batch runs, the refresh waits for its end, and
   * the batch keeps its stop button.
   *
   * @param tab Tab to refresh.
   */
  function refresh(tab: QueryTab): void {
    if (!running.value) {
      launcher.value = main
    }
    session.refresh(tab)
  }

  return { running, canRun, stopTip, stops, launch, refresh }
}
