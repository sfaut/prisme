/**
 * Warning of a change that closes the sessions of a connection while
 * transactions are open on them: saving a changed connection rolls these
 * transactions back. The window that saves it shows the warning, and its
 * button says that the transactions will be rolled back. A connection that
 * an editor uses is never deleted.
 */

import { i18n } from '@/i18n'

/**
 * Warning of the open transactions that saving a connection rolls back.
 *
 * @param count Editors of the connection with a transaction open (1 or more).
 */
export function openTransactionsNotice(count: number): string {
  return i18n.global.t('connections.open_transactions', { count }, count)
}
