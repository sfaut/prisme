/**
 * Warning of a change that closes the sessions of a connection while
 * transactions are open on them: saving a changed connection, or deleting
 * it, rolls these transactions back. The windows that make the change show
 * it, and their button says that the transactions will be rolled back.
 */

import { i18n } from '@/i18n'

/**
 * Action on a connection that closes its sessions.
 */
export type SessionClosingAction = 'save' | 'remove'

/**
 * Warning of the open transactions that an action on a connection rolls back.
 *
 * @param count Editors of the connection with a transaction open (1 or more).
 * @param action What closes their sessions: saving the connection, or removing it.
 */
export function openTransactionsNotice(count: number, action: SessionClosingAction): string {
  const t = i18n.global.t
  if (action === 'save') {
    return t('connections.transactions.save', { count }, count)
  }
  return t('connections.transactions.remove', { count }, count)
}
