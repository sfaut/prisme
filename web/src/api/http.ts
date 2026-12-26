/**
 * HTTP client of the Prisme API.
 *
 * All the routes answer in JSON. On failure, the server returns
 * `{"error": "message", "detail": {...}}` (`ErrorBody` type): the thrown
 * error carries the message that the interface writes from the detail
 * (`messages.ts`), ready to be shown to the user. A server out of reach, or
 * an answer that is not Prisme's JSON (a refusal of the HTTP layer), gets a
 * message of its own.
 */

import type { ErrorBody } from './generated/ErrorBody'
import type { ErrorDetail } from './generated/ErrorDetail'
import { i18n } from '@/i18n'
import { type Message, describe, flatText, plain, quoted } from './messages'
import { trackRead, trackWrite } from './sync'

/**
 * Error returned by the API, with its HTTP status.
 */
export class ApiError extends Error {
  /**
   * Builds the error, its text (`Error.message`) that of its message in one
   * piece.
   *
   * @param status HTTP status of the response (400, 404, 502...), 0 when the server is out of reach.
   * @param said Message for the user.
   * @param detail What went wrong, as the server told it; absent for an
   *     answer that is not Prisme's JSON, or a server out of reach.
   */
  constructor(
    readonly status: number,
    readonly said: Message,
    readonly detail: ErrorDetail | null = null,
  ) {
    super(flatText(said))
    this.name = 'ApiError'
  }
}

/**
 * Message when the Prisme server does not answer at all.
 */
export function unreachable(): Message {
  return plain(i18n.global.t('errors.unreachable'))
}

/**
 * Largest body of a request kept alive (`keepalive`), in bytes: browsers
 * refuse a larger one before sending it, with the same `TypeError` as a
 * server out of reach (Fetch standard, 65,536 bytes for all the requests
 * kept alive of a page).
 */
export const KEEPALIVE_MAX_BYTES = 65_536

/**
 * Sends a request with `fetch`; a network failure (server stopped) becomes
 * an `ApiError` with a message for the user.
 *
 * @param path Path of the route.
 * @param init Options of `fetch`.
 * @throws {ApiError} If the server is out of reach.
 */
export async function fetchApi(path: string, init?: RequestInit): Promise<Response> {
  try {
    return await fetch(path, init)
  } catch (failure) {
    if (failure instanceof TypeError) {
      throw new ApiError(0, unreachable())
    }
    throw failure
  }
}

/**
 * HTTP methods used by the API.
 */
type Method = 'GET' | 'POST' | 'PUT' | 'DELETE'

/**
 * Options of a request.
 */
export interface RequestOptions {
  /**
   * Lets the request outlive the page, for a save made as the page closes.
   * The browser refuses such a request beyond `KEEPALIVE_MAX_BYTES`: a
   * larger body goes as an ordinary request, which ends if the page stays
   * open (hidden), and may be cut if it closes.
   */
  keepalive?: boolean
  /**
   * Whether the request reads or writes the internal database (true by
   * default): it then shows in the synchronisation state of the top bar,
   * reading for a GET, writing otherwise.
   *
   * `false` for the requests that work elsewhere: on a target server (probe
   * of a connection), or on the server's own data (version, keywords of a
   * dialect, analysis or beautification of SQL). Counted, they would show a
   * synchronisation that is not one, and the failure of a probe (a target
   * server out of reach) would show as a failed save of the user's data.
   */
  sync?: boolean
  /**
   * Reading of the text of the answer, when it is not that of `JSON.parse`.
   */
  read?: (text: string) => unknown
}

/**
 * Sends a request to the API and returns the JSON body of the response.
 *
 * @param method HTTP method.
 * @param path Path of the route, for example `/api/connections`.
 * @param body Body to send as JSON, absent for a GET.
 * @param options Options of the request.
 * @returns The body of the response, `undefined` if it is empty.
 * @throws {ApiError} If the server answers with an error status.
 */
export async function request<T>(
  method: Method,
  path: string,
  body?: unknown,
  options: RequestOptions = {},
): Promise<T> {
  const sent = send<T>(method, path, body, options)
  if (options.sync === false) {
    return sent
  }
  return method === 'GET' ? trackRead(sent) : trackWrite(sent)
}

/**
 * Sends a request to the API, without tracking it.
 *
 * @param method HTTP method.
 * @param path Path of the route.
 * @param body Body to send as JSON, absent for a GET.
 * @param options Options of the request.
 * @returns The body of the response, `undefined` if it is empty.
 * @throws {ApiError} If the server answers with an error status.
 */
async function send<T>(
  method: Method,
  path: string,
  body: unknown,
  options: RequestOptions,
): Promise<T> {
  const json = body === undefined ? undefined : JSON.stringify(body)
  const response = await fetchApi(path, {
    method,
    keepalive:
      options.keepalive === true &&
      (json === undefined || new TextEncoder().encode(json).length <= KEEPALIVE_MAX_BYTES),
    headers: json === undefined ? {} : { 'Content-Type': 'application/json' },
    body: json,
  })
  if (!response.ok) {
    throw await toApiError(response)
  }
  const text = await response.text()
  return (text === '' ? undefined : (options.read ?? JSON.parse)(text)) as T
}

/**
 * Turns an error response into an `ApiError`: the message written from the
 * server's detail, or, for an answer that is not Prisme's JSON, its status
 * and its text, quoted; a body too large for the route (413) says so.
 *
 * @param response Response whose status is an error.
 */
export async function toApiError(response: Response): Promise<ApiError> {
  const text = await response.text()
  const detail = detailOf(text)
  if (detail !== null) {
    return new ApiError(response.status, describe(detail), detail)
  }
  const refusal =
    response.status === 413
      ? i18n.global.t('errors.request_too_large')
      : i18n.global.t('errors.request_refused', { status: response.status })
  const said = text.trim() === '' ? plain(`${refusal}.`) : quoted(refusal, text.trim())
  return new ApiError(response.status, said)
}

/**
 * Detail of an error body of Prisme, `null` if the body is not one.
 *
 * @param text Body of the response.
 */
function detailOf(text: string): ErrorDetail | null {
  try {
    return (JSON.parse(text) as Partial<ErrorBody>).detail ?? null
  } catch {
    return null
  }
}
