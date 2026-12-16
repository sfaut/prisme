/**
 * Message of a failure, for the messages of the interface.
 *
 * An error of the API (`ApiError`) carries the message written from what
 * the server told; another error thrown by the code shows its text; any
 * other value (a rejected string, for example) is shown as it is.
 */

import { ApiError } from './http'
import { type Message, plain } from './messages'

/**
 * Message of a caught or rejected value.
 *
 * @param failure Value caught or rejected.
 */
export function errorMessage(failure: unknown): Message {
  if (failure instanceof ApiError) {
    return failure.said
  }
  return plain(failure instanceof Error ? failure.message : String(failure))
}
