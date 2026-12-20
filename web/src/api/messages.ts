/**
 * Messages of the errors sent by the server, written by the interface.
 *
 * The server tells what went wrong as data (`ErrorDetail`: a code and its
 * parameters); the interface writes the message, in the user's language.
 * A message (`Message`) holds two parts, kept apart:
 *
 * - the text that Prisme writes, here, in French (the interface becomes
 *   multilingual later);
 * - the answer of another program (the target server, the driver, the
 *   system, the SQL parser), as it wrote it, in its own language, with the
 *   sentence that says who wrote it; `UiMessage` shows it preformatted.
 *
 * The `switch` on the codes is exhaustive: `vue-tsc` refuses a code without
 * its message.
 */

import type { ConnectFailure } from './generated/ConnectFailure'
import type { EngineAnswer } from './generated/EngineAnswer'
import type { ErrorDetail } from './generated/ErrorDetail'
import type { FailureCause } from './generated/FailureCause'
import type { Field } from './generated/Field'
import type { Flavor } from './generated/Flavor'
import type { LocationError } from './generated/LocationError'
import { FLAVORS } from './flavors'
import { QUALIFIED_KIND_STATEMENTS } from './qualifiedNames'
import { WRITE_KIND_STATEMENTS } from './writeKinds'

/**
 * Label of each field, as the forms show it.
 */
const FIELD_LABELS: Record<Field, string> = {
  name: 'Nom',
  host: 'Hôte',
  username: 'Compte',
  database_name: 'Base',
  port: 'Port',
  tls_authority: 'Certificat d’autorité',
  init_sql: 'À la connexion',
  session_timeout_minutes: 'Session gardée',
  first_name: 'Prénom',
  last_name: 'Nom',
  history_retention_days: 'Rétention historique',
  debug_retention_days: 'Rétention debug',
  closed_editors_retention_days: 'Éditeurs fermés',
  indent_size: 'Indentation',
  editor_save_ms: 'Enregistrement du texte',
  editor_max_megabytes: 'Taille du texte',
  concat_max_bytes: 'GROUP_CONCAT',
  pivot_refresh_ms: 'Mise à jour du Pivoteur',
  remote_connect_timeout_seconds: 'Délai de connexion',
  remote_download_timeout_minutes: 'Durée d’un téléchargement',
  remote_max_mebibytes: 'Taille la plus grande',
  remote_cache_days: 'Copies inutilisées',
  alias: 'Schéma',
  allowed_folder: 'Dossier autorisé',
  time_zone: 'Fuseau horaire',
  description: 'Description',
  badge: 'Badge',
}

/**
 * Unit of the numbers of a field, with its leading space, if it has one.
 */
const FIELD_UNITS: Partial<Record<Field, string>> = {
  session_timeout_minutes: ' minutes',
  history_retention_days: ' jours',
  debug_retention_days: ' jours',
  closed_editors_retention_days: ' jours',
  indent_size: ' espaces',
  editor_save_ms: ' millisecondes',
  editor_max_megabytes: ' Mo',
  concat_max_bytes: ' octets',
  pivot_refresh_ms: ' millisecondes',
  remote_connect_timeout_seconds: ' secondes',
  remote_download_timeout_minutes: ' minutes',
  remote_max_mebibytes: ' Mio',
  remote_cache_days: ' jours',
}

/**
 * Number in French notation (`50 000`).
 *
 * @param value Number.
 */
/**
 * A megabyte, in bytes: the sizes shown are in units of the SI.
 */
export const MEGABYTE = 1_000_000

function number(value: number): string {
  return value.toLocaleString('fr-FR')
}

/**
 * Size in megabytes (10^6 bytes), to the tenth, in French notation (`12,4 Mo`).
 *
 * @param bytes Size in bytes.
 */
export function megabytes(bytes: number): string {
  const value = bytes / MEGABYTE
  return `${value.toLocaleString('fr-FR', { maximumFractionDigits: 1 })} Mo`
}

/**
 * Answer of another program than Prisme (target server, driver, system,
 * SQL parser), as it wrote it.
 */
export interface Answer {
  /**
   * Sentence of Prisme that says who wrote it, without its colon
   * (`PostgreSQL a répondu (42P01 undefined_table)`).
   */
  author: string
  /**
   * Text of the answer, as it was written: its spaces and line breaks kept.
   */
  text: string
}

/**
 * Message for the user: the text of Prisme, then the answer of another
 * program that explains it, if any.
 */
export interface Message {
  /**
   * Sentences of Prisme, empty when the message is only an answer.
   */
  text: string
  /**
   * Answer quoted after the text, `null` if none.
   */
  answer: Answer | null
}

/**
 * Message of Prisme alone, without an answer.
 *
 * @param text Sentences of Prisme.
 */
export function plain(text: string): Message {
  return { text, answer: null }
}

/**
 * Message that is only the answer of another program.
 *
 * @param author Sentence that says who wrote it, without its colon.
 * @param text Text of the answer, as it was written.
 */
export function quoted(author: string, text: string): Message {
  return { text: '', answer: { author, text } }
}

/**
 * Message preceded by text of Prisme, written right before its own: the
 * caller gives the separator (`" : "`, a blank line).
 *
 * @param before Text written before, its separator included.
 * @param message Message to complete.
 */
export function prefixed(before: string, message: Message): Message {
  return { text: `${before}${message.text}`, answer: message.answer }
}

/**
 * Message after a sentence of Prisme, a blank line between them.
 *
 * @param sentence Sentence of Prisme.
 * @param message Message that follows it.
 */
export function after(sentence: string, message: Message): Message {
  return prefixed(message.text === '' ? sentence : `${sentence}\n\n`, message)
}

/**
 * Message written as one text, for what only takes text (journal of the
 * notifications, tooltip, diagnostic of the editor): its text, then the
 * author of its answer and the answer.
 *
 * @param message Message.
 */
export function flatText(message: Message): string {
  if (message.answer === null) {
    return message.text
  }
  const answer = `${message.answer.author} :\n\n${message.answer.text}`
  return message.text === '' ? answer : `${message.text}\n\n${answer}`
}

/**
 * Line of a statement where an engine places its error, followed by a caret
 * under the character, as `psql` writes them (`LINE 2: …` then `^`); tabs
 * kept under tabs, so that the caret stays under its character.
 *
 * @param statement Statement that failed.
 * @param position Character where the error is, counted from 1.
 */
function errorLine(statement: string, position: number): string {
  const before = Array.from(statement)
    .slice(0, position - 1)
    .join('')
  const start = before.lastIndexOf('\n') + 1
  const end = statement.indexOf('\n', start)
  const line = statement.slice(start, end === -1 ? undefined : end).replace(/\r$/, '')
  const label = `LINE ${before.split('\n').length}: `
  const under = Array.from(before.slice(start), (character) => (character === '\t' ? '\t' : ' '))
  return `${label}${line}\n${' '.repeat(label.length)}${under.join('')}^`
}

/**
 * Text of the answer of an engine, as `psql` writes it after the level of
 * the error: its message, the line of the statement where the error is with
 * its caret, then the detail and the hint of the engine
 * (`docs/ROADMAP-POSTGRESQL.md`, decision 52).
 *
 * @param answer Answer of the engine.
 * @param statement Statement that failed, `''` when unknown.
 */
function engineText(answer: EngineAnswer, statement: string): string {
  return [
    answer.message,
    ...(answer.position === undefined || statement === ''
      ? []
      : [errorLine(statement, answer.position)]),
    ...(answer.detail === undefined ? [] : [`DETAIL:  ${answer.detail}`]),
    ...(answer.hint === undefined ? [] : [`HINT:  ${answer.hint}`]),
  ].join('\n')
}

/**
 * Answer of the target server, or message of the driver or of the system,
 * with its author.
 *
 * @param cause Text and author of the failure.
 * @param flavor Flavor of the server, when known.
 * @param statement
 *     Statement that failed, `''` when unknown: an engine that places its
 *     error in it gets the line of the error quoted.
 */
function causeAnswer(cause: FailureCause, flavor: Flavor | null = null, statement = ''): Message {
  switch (cause.source) {
    case 'server': {
      const server = flavor === null ? 'Le serveur' : `Le serveur ${FLAVORS[flavor].name}`
      const reference = `erreur ${cause.number}, SQLSTATE ${cause.sqlstate}`
      return quoted(`${server} a répondu (${reference})`, cause.message)
    }
    case 'engine': {
      const engine = flavor === null ? 'Le moteur' : FLAVORS[flavor].name
      // A code that is a number (SQLite) completes the name; one that is a
      // name (`DatabaseCatalog` of DuckDB's C interface) repeats it.
      const code = /^\d+$/.test(cause.code) ? `, code ${cause.code}` : ''
      return quoted(`${engine} a répondu (${cause.name}${code})`, engineText(cause, statement))
    }
    case 'driver': {
      const driver = flavor === null ? '' : ` (${FLAVORS[flavor].driver})`
      return quoted(`Le pilote de connexion${driver} a signalé`, cause.message)
    }
    case 'system':
      return quoted('Le système a signalé', cause.message)
  }
}

/**
 * Message of Prisme, followed by the text that explains it.
 *
 * @param sentence Sentence of Prisme.
 * @param cause Text and author of the failure.
 * @param flavor Flavor of the server, when known.
 * @param statement Statement that failed, `''` when unknown.
 */
function withCause(
  sentence: string,
  cause: FailureCause,
  flavor: Flavor | null = null,
  statement = '',
): Message {
  return after(sentence, causeAnswer(cause, flavor, statement))
}

/**
 * Message of a failed connection.
 *
 * @param failure Why the connection could not open.
 */
export function connectMessage(failure: ConnectFailure): Message {
  switch (failure.reason) {
    case 'refused':
      return plain(
        `${failure.address} refuse la connexion : aucun serveur n’écoute sur ce port, ou il n’accepte que les connexions locales (bind-address).`,
      )
    case 'unreachable':
      return plain(
        `${failure.address} est injoignable : serveur arrêté, adresse erronée ou pare-feu.`,
      )
    case 'timeout':
      return plain(
        `${failure.address} ne répond pas (délai de ${failure.seconds} s dépassé) : serveur arrêté, adresse ou port erronés, ou pare-feu.`,
      )
    case 'access_denied':
      return withCause(
        `Accès refusé au compte « ${failure.username} » : mot de passe erroné, ou compte non autorisé depuis cette machine.`,
        failure.cause,
      )
    case 'host_not_allowed':
      return withCause(
        `Le serveur refuse les connexions de cette machine : aucun compte « ${failure.username} » n’y est autorisé depuis cette adresse.`,
        failure.cause,
      )
    case 'unknown_database':
      return plain(`La base « ${failure.database} » n’existe pas sur ${failure.address}.`)
    case 'database_access_denied':
      return plain(
        `Le compte « ${failure.username} » n’a pas accès à la base « ${failure.database} ».`,
      )
    case 'server_refused':
      return withCause(`${failure.address} refuse la connexion.`, failure.cause)
    case 'tls_unavailable':
      return plain(
        `${failure.address} n’offre pas TLS, que le chiffrement choisi pour la connexion exige.`,
      )
    case 'tls_required':
      return withCause(
        `${failure.address} n’accepte que les connexions chiffrées (TLS), que la connexion désactive.`,
        failure.cause,
      )
    case 'tls_certificate':
      return withCause(
        `Le certificat de ${failure.address} est refusé : vérifiez le certificat d’autorité de la connexion, ou le nom de l’hôte.`,
        failure.cause,
      )
    case 'unsupported_authentication':
      return plain(
        `Le compte « ${failure.username} » utilise une méthode d’authentification que Prisme ne prend pas en charge (${failure.plugin}).`,
      )
    case 'file_not_found':
      return plain(`Le fichier ${failure.location} n’existe pas.`)
    case 'not_a_database':
      return withCause(`${failure.location} n’est pas une base de données.`, failure.cause)
    case 'file_unreadable':
      return withCause(`Impossible d’ouvrir ${failure.location}.`, failure.cause)
    case 'location':
      return locationMessage(failure.error)
    case 'other':
      return withCause(`Connexion impossible à ${failure.address}.`, failure.cause)
  }
}

/**
 * Message of a location refused, or that could not be reached.
 *
 * @param error Why the location is refused or unreachable.
 */
export function locationMessage(error: LocationError): Message {
  switch (error.code) {
    case 'empty':
      return plain('Aucun emplacement n’est saisi.')
    case 'too_long':
      return plain(`L’emplacement dépasse ${error.max} caractères.`)
    case 'relative_path':
      return plain(`${error.address} : le chemin doit être absolu.`)
    case 'invalid_url':
      return plain(`${error.address} : adresse illisible.`)
    case 'credentials':
      return plain(`${error.address} : un emplacement web doit être public, sans compte.`)
    case 'not_served':
      return plain(`Le protocole ${error.scheme} n’est pas encore supporté par Prisme.`)
    case 'unknown_scheme':
      return plain(`Le protocole ${error.scheme} est inconnu.`)
    case 'already_exists':
      return plain(`${error.address} existe déjà.`)
    case 'too_large':
      return plain(
        `Le fichier dépasse ${error.max_bytes} octets, la taille permise par les préférences.`,
      )
    case 'not_creatable':
      return plain(`Prisme ne peut pas créer de base par le protocole ${error.scheme}.`)
    case 'unreachable':
      return quoted(`${error.address} est injoignable`, error.message)
  }
}

/**
 * Message of an error sent by the server.
 *
 * @param detail What went wrong.
 * @param statement
 *     Statement that failed, `''` when unknown: the line where an engine
 *     places its error is quoted from it.
 */
export function describe(detail: ErrorDetail, statement = ''): Message {
  switch (detail.code) {
    case 'not_found':
      return plain('Élément introuvable : il a peut-être été supprimé.')
    case 'internal':
      return plain('Erreur interne de Prisme : le détail est dans le journal du serveur.')
    case 'no_connection':
      return plain('Aucune connexion n’est choisie pour cet éditeur.')
    case 'field_length': {
      const label = FIELD_LABELS[detail.field]
      const bounds =
        detail.min === 0
          ? `${number(detail.max)} caractères au plus`
          : `entre ${number(detail.min)} et ${number(detail.max)} caractères`
      return plain(`${label} : ${bounds}, ${number(detail.length)} reçus.`)
    }
    case 'unreadable_connection_url':
      return plain(`Ce texte n’est pas une URL de connexion (${detail.reason}).`)
    case 'unknown_url_scheme':
      return plain(
        `Aucun moteur ne lit les URL « ${detail.scheme}:// » : PostgreSQL lit postgresql://, MySQL et MariaDB mysql:// et mariadb://.`,
      )
    case 'database_change_in_transaction':
      return plain(
        'Changement de base refusé : une transaction est ouverte. La valider ou l’annuler d’abord.',
      )
    case 'name_bytes':
      return plain(
        `${FIELD_LABELS[detail.field]} : ${number(detail.max)} octets au plus en UTF-8, ${number(detail.length)} reçus ; le serveur couperait un nom plus long.`,
      )
    case 'field_range': {
      const unit = FIELD_UNITS[detail.field] ?? ''
      return plain(
        `${FIELD_LABELS[detail.field]} : valeur attendue entre ${number(detail.min)} et ${number(detail.max)}${unit}.`,
      )
    }
    case 'editor_text_too_large':
      return plain(
        `Texte de l’éditeur trop volumineux : ${megabytes(detail.bytes)}, au-delà de la limite de ${number(detail.max_megabytes)} Mo (Préférences, Éditeur SQL, Taille du texte).`,
      )
    case 'row_limit_not_allowed':
      return plain(
        `Limite de ${number(detail.value)} lignes non proposée : choisir parmi ${detail.choices.map(number).join(', ')}.`,
      )
    case 'duplicate_connection_name':
      return plain(`Une connexion nommée « ${detail.name} » existe déjà.`)
    case 'duplicate_library_folder':
      return plain(`Un dossier nommé « ${detail.name} » existe déjà à cet endroit.`)
    case 'library_folder_not_empty':
      return plain('Le dossier n’est pas vide : déplacer d’abord ses éditeurs et ses dossiers.')
    case 'library_folder_cycle':
      return plain('Un dossier ne se déplace ni dans lui-même ni dans l’un de ses sous-dossiers.')
    case 'settings_family':
      return plain(`Les réglages envoyés ne conviennent pas au moteur « ${detail.engine} ».`)
    case 'main_database_first':
      return plain('La base principale est requise.')
    case 'too_many_databases':
      return plain(`${number(detail.max)} bases attachées au plus, en plus de la base principale.`)
    case 'duplicate_alias':
      return plain(
        `Le schéma « ${detail.alias} » est donné deux fois (sans tenir compte de la casse).`,
      )
    case 'reserved_alias':
      return plain(
        `Le schéma « ${detail.alias} » est réservé par le moteur : choisir un autre nom.`,
      )
    case 'location':
      return prefixed(`Schéma « ${detail.alias} » : `, locationMessage(detail.error))
    case 'not_remote':
      return plain(
        `La base « ${detail.alias} » n’est pas distante : seule une base lue sur le web s’importe dans un fichier.`,
      )
    case 'invalid_tls_authority':
      return after(
        'Le certificat d’autorité est illisible : un ou plusieurs certificats PEM sont attendus (-----BEGIN CERTIFICATE-----).',
        quoted('Le lecteur de certificats a signalé', detail.reason),
      )
    case 'invalid_time_zone':
      return plain(`« ${detail.value} » n’est pas un nom de fuseau horaire (Europe/Paris, UTC…).`)
    case 'invalid_language':
      return plain(`« ${detail.value} » n’est pas un code de langue (fr, en…).`)
    case 'relative_folder':
      return plain(`Le dossier autorisé « ${detail.folder} » doit être un chemin absolu.`)
    case 'duplicate_folder':
      return plain(`Le dossier autorisé « ${detail.folder} » est donné deux fois.`)
    case 'init_sql_not_understood':
      return plain(`À la connexion : Prisme ne comprend pas la requête « ${detail.statement} ».`)
    case 'init_sql_global_setting':
      return plain(
        `À la connexion : « ${detail.statement} » est un réglage global, qui changerait tout le serveur ; seuls les réglages de session sont permis.`,
      )
    case 'init_sql_not_setting':
      return plain(
        `À la connexion : seuls les réglages de session (SET …) sont permis, « ${detail.statement} » en est un autre.`,
      )
    case 'connect':
      return connectMessage(detail.failure)
    case 'missing_version':
      return plain('Le serveur n’a pas donné sa version.')
    case 'init_query_failed':
      return withCause(
        `Échec de la requête de connexion « ${detail.statement} ».`,
        detail.cause,
        null,
        detail.statement,
      )
    case 'query_failed':
      return causeAnswer(detail.cause, detail.flavor, statement)
    case 'catalog_unreadable': {
      const what = detail.schema === null ? 'liste des bases' : `base « ${detail.schema} »`
      return withCause(`Lecture du catalogue impossible (${what}).`, detail.cause, detail.flavor)
    }
    case 'query_interrupted':
      return plain('Requête interrompue par l’utilisateur.')
    case 'session_closed':
      return plain('Session fermée avant la fin de la requête.')
    case 'connection_closed_by_server':
      return plain(
        'Le serveur a fermé la connexion de la session (COMMIT RELEASE ou ROLLBACK RELEASE, completion_type = 2, KILL, arrêt ou redémarrage du serveur…) : « Reconnecter », ou une requête exécutée, en ouvre une nouvelle.',
      )
    case 'no_query':
      return plain('Aucune requête à exécuter.')
    case 'multiple_queries':
      return plain(`${number(detail.count)} requêtes reçues : une seule à la fois.`)
    case 'query_skipped':
      return plain('Requête non exécutée : une requête précédente du lot a échoué.')
    case 'write_read_only':
      return plain(
        'Écriture refusée : les sessions sont en lecture seule (Préférences, Protections, « Sessions en lecture seule »).',
      )
    case 'write_not_allowed': {
      const statements = detail.kinds.map((kind) => WRITE_KIND_STATEMENTS[kind]).join(', ')
      return plain(
        detail.kinds.length > 1
          ? `Écriture refusée : ${statements} ne sont pas autorisés (Préférences, Protections, « Écritures autorisées »).`
          : `Écriture refusée : ${statements} n’est pas autorisé (Préférences, Protections, « Écritures autorisées »).`,
      )
    }
    case 'unqualified_name': {
      const statements = detail.kinds.map((kind) => QUALIFIED_KIND_STATEMENTS[kind]).join(', ')
      return plain(
        `Instruction refusée : ${statements} doit nommer la base de son objet (ma_base.mon_objet), pour ne pas toucher par erreur un objet d’une autre base. Écrire le nom avec sa base, ou décocher cette instruction (Préférences, Protections, « Nom de base obligatoire »).`,
      )
    }
    case 'attach_path_in_memory':
      return plain(
        `ATTACH refusé : la base principale de la connexion est en mémoire (memdb), où le chemin ${detail.path} ouvrirait une base vide au lieu du fichier. Nommer le fichier par son URI : ATTACH '${detail.uri}' AS …`,
      )
    case 'write_forbidden':
      return plain(
        'Écriture refusée : aucun paramètre n’autorise cette instruction (appel de procédure, base de données, déclencheur, compte, fichier, réglage du serveur…).',
      )
    case 'read_write_transaction_read_only':
      return plain(
        'Transaction refusée : elle lèverait la lecture seule des sessions (Préférences, Protections, « Sessions en lecture seule »). START TRANSACTION et BEGIN restent possibles.',
      )
    case 'xa_transaction_unsupported':
      return plain(
        'Transactions distribuées non prises en charge par Prisme (XA START, XA PREPARE, XA COMMIT… ; PREPARE TRANSACTION, COMMIT PREPARED…).',
      )
    case 'refresh_refused':
      return plain('Rafraîchissement refusé : cette requête ne se réexécute que depuis l’éditeur.')
    case 'unparsed_query_refused':
      return plain(
        'Requête refusée : Prisme ne sait pas l’analyser, il ne peut donc pas vérifier qu’elle est une lecture.',
      )
    case 'settings_unreadable':
      return plain(
        'Paramètres de l’utilisateur illisibles : le détail est dans le journal du serveur.',
      )
    case 'invalid_message':
      return after(
        `Le serveur ne comprend pas un message de l’interface.`,
        quoted('Le lecteur JSON a signalé', detail.cause),
      )
    case 'query_not_understood':
      return after(
        `Requête non comprise par Prisme.`,
        quoted('L’analyseur SQL a signalé', detail.cause),
      )
    case 'export_not_read':
      return plain('Export refusé : seule une lecture (SELECT, SHOW…) a des lignes à exporter.')
    case 'duplicate_columns':
      return plain(`Export refusé : colonnes de même nom (${detail.names.join(', ')}).`)
    case 'export_file':
      return after(
        `Fichier d’export non créé, non écrit ou non supprimé : il est peut-être ouvert dans un autre programme.`,
        quoted('Le système a signalé', detail.cause),
      )
    case 'export_file_missing':
      return plain(
        `Fichier d’export absent du dossier des exports (${detail.file}) : il a été supprimé ou déplacé hors de Prisme.`,
      )
    case 'outside_allowed_folders':
      return plain(`Chemin hors des dossiers autorisés de la connexion : ${detail.path}.`)
    case 'folder_unreadable':
      return after(
        `Dossier illisible (${detail.path}).`,
        quoted('Le système a signalé', detail.cause),
      )
    case 'file_not_read':
      return plain(
        `Fichier que le moteur de la connexion ne lit pas comme une table : ${detail.path}.`,
      )
  }
}
