/**
 * Synchronisation with the internal database, as shown in the top bar.
 *
 * Every request that reads or writes the internal database is counted while
 * it runs (`trackRead`, `trackWrite`, used by `request`). When the server
 * refuses a write, the state is `failed` until a later write is accepted,
 * its cause in `syncFailure`; a refused read leaves the state alone, its
 * error shows where it was asked.
 * The saves made with a delay (text of the editors, displays) declare their
 * changes here (`markPending`) until their save ends: the state tells a
 * change waiting for its delay (`pending`) from a save under way
 * (`writing`).
 */

import { computed, reactive, ref } from 'vue'

import { errorMessage } from './errorMessage'
import type { Message } from './messages'

/**
 * `idle` before any exchange with the internal database, `reading` while a
 * read runs, `pending` while a change waits for the delay of its save,
 * `writing` while a save runs, `failed` after a refused write, `synced` when
 * everything is read and saved.
 */
export type SyncState = 'idle' | 'reading' | 'pending' | 'writing' | 'failed' | 'synced'

/**
 * Reads running.
 */
const reading = ref(0)

/**
 * Writes running.
 */
const writing = ref(0)

/**
 * Whether an exchange with the internal database has started since the page opened.
 */
const exchanged = ref(false)

/**
 * Cause of the refusal of the last write, `null` if it was accepted.
 */
const refused = ref<Message | null>(null)

/**
 * Cause of the refusal of the last write, as the interface writes it,
 * `null` while the writes are accepted.
 */
export const syncFailure = computed(() => refused.value)

/**
 * Changes waiting to be saved, by key (`markPending`).
 */
const pending = reactive(new Set<string>())

/**
 * Synchronisation state, shown in the top bar. A refused write comes first,
 * then the saves running, then the changes waiting, which matter more than
 * the reads.
 */
export const syncState = computed<SyncState>(() => {
  if (refused.value !== null) {
    return 'failed'
  }
  if (writing.value > 0) {
    return 'writing'
  }
  if (pending.size > 0) {
    return 'pending'
  }
  if (reading.value > 0) {
    return 'reading'
  }
  return exchanged.value ? 'synced' : 'idle'
})

/**
 * Follows a read of the internal database until its answer.
 *
 * @param read The read, already sent.
 * @returns The answer of the read, unchanged.
 * @throws The failure of the read, unchanged.
 */
export async function trackRead<T>(read: Promise<T>): Promise<T> {
  exchanged.value = true
  reading.value++
  try {
    return await read
  } finally {
    reading.value--
  }
}

/**
 * Follows a write to the internal database until its answer.
 *
 * @param write The write, already sent.
 * @returns The answer of the write, unchanged.
 * @throws The failure of the write, after keeping its cause.
 */
export async function trackWrite<T>(write: Promise<T>): Promise<T> {
  exchanged.value = true
  writing.value++
  try {
    const result = await write
    refused.value = null
    return result
  } catch (failure) {
    refused.value = errorMessage(failure)
    throw failure
  } finally {
    writing.value--
  }
}

/**
 * Declares a change waiting to be saved.
 *
 * @param key Name of the change, unique for what it concerns.
 */
export function markPending(key: string): void {
  exchanged.value = true
  pending.add(key)
}

/**
 * Declares a change saved, or abandoned after a refused save.
 *
 * @param key Name given to `markPending`.
 */
export function clearPending(key: string): void {
  pending.delete(key)
}
