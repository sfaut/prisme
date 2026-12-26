/**
 * WebSocket of the tests of the sessions, and the first message of a session.
 */

import type { ServerMessage } from '@/api/generated/ServerMessage'

import { MYSQL_CAPABILITIES } from './capabilities'

/**
 * WebSocket of the tests: it keeps the sessions opened, without a network.
 */
export class FakeSocket {
  static opened: FakeSocket[] = []

  /**
   * Listeners of the page, by event.
   */
  listeners = new Map<string, ((event: { data?: string }) => void)[]>()

  /**
   * Messages sent by the page, parsed.
   */
  sent: unknown[] = []

  constructor(public url: string) {
    FakeSocket.opened.push(this)
  }

  addEventListener(type: string, listener: (event: { data?: string }) => void): void {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), listener])
  }

  send(data: string): void {
    this.sent.push(JSON.parse(data))
  }

  close(): void {
    //
  }

  /**
   * Delivers an event of the server to the page: a message, or the closing.
   *
   * @param type Type of the event.
   * @param message Message of the server, for `message`.
   */
  emit(type: 'message' | 'close', message?: ServerMessage): void {
    const event = message === undefined ? {} : { data: JSON.stringify(message) }
    for (const listener of this.listeners.get(type) ?? []) {
      listener(event)
    }
  }
}

/**
 * `ready` message of a session on the `shop` database.
 */
export const READY: ServerMessage = {
  type: 'ready',
  server: {
    flavor: 'mariadb',
    version: '11.3.2',
    ansi_quotes: false,
    no_backslash_escapes: false,
    oldest_supported: null,
    capabilities: MYSQL_CAPABILITIES,
  },
  namespace: ['shop'],
  transaction: 'none',
}
