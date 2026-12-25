import { mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { defineComponent, reactive } from 'vue'

import type { QueryTab, RunTarget, SessionStatus } from '@/api/querySession/state'

import { useRunControls } from '../runControls'

/**
 * Controls of two buttons, on a session whose stage the test sets.
 */
function controlsOf(status: SessionStatus) {
  const session = {
    state: reactive({ status }),
    run: vi.fn<(text: string, target?: RunTarget) => void>(),
    refresh: vi.fn<(tab: QueryTab) => void>(),
  }
  let controls!: ReturnType<typeof useRunControls<'one' | 'all'>>
  mount(
    defineComponent({
      setup() {
        controls = useRunControls<'one' | 'all'>(session, 'one')
        return () => null
      },
    }),
  )
  return { session, controls }
}

/**
 * Tab to refresh: the controls only hand it to the session.
 */
const TAB = {} as QueryTab

describe('useRunControls', () => {
  it('turns into a stop button the button that launched the run, and it alone', () => {
    const { session, controls } = controlsOf('ready')
    controls.launch('all', 'SELECT 1', { cursor: 3 })
    expect(session.run).toHaveBeenCalledWith('SELECT 1', { cursor: 3 })
    expect(controls.stops('all')).toBe(false)

    session.state.status = 'running'
    expect(controls.stops('all')).toBe(true)
    expect(controls.stops('one')).toBe(false)
    expect(controls.canRun.value).toBe(false)
  })

  it('starts a run on a ready or closed session only', () => {
    const { session, controls } = controlsOf('connecting')
    expect(controls.canRun.value).toBe(false)
    session.state.status = 'closed'
    expect(controls.canRun.value).toBe(true)
  })

  it('counts a refresh as launched by the main button, unless a batch runs', () => {
    const { session, controls } = controlsOf('ready')
    controls.launch('all', 'SELECT 1', {})
    session.state.status = 'running'
    controls.refresh(TAB)
    expect(controls.stops('all')).toBe(true)

    session.state.status = 'ready'
    controls.refresh(TAB)
    session.state.status = 'running'
    expect(controls.stops('one')).toBe(true)
    expect(session.refresh).toHaveBeenCalledTimes(2)
  })
})
