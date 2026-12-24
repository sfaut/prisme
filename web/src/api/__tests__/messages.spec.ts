import { afterEach, describe, expect, it } from 'vitest'

import { setLanguage } from '@/i18n'

import {
  after,
  describe as describeMessage,
  flatText,
  locationMessage,
  megabytes,
  plain,
  prefixed,
  quoted,
} from '../messages'
import type { ConnectFailure } from '../generated/ConnectFailure'
import type { ErrorDetail } from '../generated/ErrorDetail'

/**
 * Message of an error, in one text: its sentences, then the author of its
 * answer and the answer.
 *
 * @param detail What went wrong.
 */
function describeError(detail: ErrorDetail): string {
  return flatText(describeMessage(detail))
}

describe('messages of the errors', () => {
  afterEach(async () => {
    await setLanguage('fr')
  })

  it('writes the messages of Prisme in the language shown, with its plurals and its notation', async () => {
    await setLanguage('en')
    expect(
      describeError({ code: 'field_length', field: 'host', min: 1, max: 253, length: 3000 }),
    ).toBe('Host: between 1 and 253 characters, 3,000 received.')
    expect(describeError({ code: 'write_not_allowed', kinds: ['insert', 'update'] })).toContain(
      'are not allowed',
    )
    await setLanguage('de')
    expect(describeError({ code: 'no_query' })).toBe('Keine Abfrage auszuführen.')
  })

  it('writes the messages of Prisme in French, with their parameters', () => {
    expect(
      describeError({ code: 'field_length', field: 'host', min: 1, max: 253, length: 300 }),
    ).toBe('Hôte : entre 1 et 253 caractères, 300 reçus.')
    expect(
      describeError({ code: 'field_length', field: 'name', min: 0, max: 100, length: 120 }),
    ).toBe('Nom : 100 caractères au plus, 120 reçus.')
    expect(describeError({ code: 'unknown_url_scheme', scheme: 'https' })).toBe(
      'Aucun moteur ne lit les URL « https:// » : PostgreSQL lit postgresql://, MySQL et MariaDB mysql:// et mariadb://.',
    )
    expect(describeError({ code: 'database_change_in_transaction' })).toBe(
      'Changement de base refusé : une transaction est ouverte. La valider ou l’annuler d’abord.',
    )
    expect(describeError({ code: 'name_bytes', field: 'database_name', max: 63, length: 64 })).toBe(
      'Base : 63 octets au plus en UTF-8, 64 reçus ; le serveur couperait un nom plus long.',
    )
    expect(
      describeError({ code: 'field_range', field: 'history_retention_days', min: 1, max: 3650 }),
    ).toBe('Rétention historique : valeur attendue entre 1 et 3 650 jours.')
    expect(describeError({ code: 'query_interrupted' })).toBe(
      'Requête interrompue par l’utilisateur.',
    )
    expect(describeError({ code: 'query_skipped' })).toBe(
      'Requête non exécutée : une requête précédente du lot a échoué.',
    )
  })

  it('tells the size of a text of an editor too large, and the setting to change', () => {
    expect(
      describeError({ code: 'editor_text_too_large', bytes: 12_400_000, max_megabytes: 10 }),
    ).toBe(
      'Texte de l’éditeur trop volumineux : 12,4 Mo, au-delà de la limite de 10 Mo (Préférences, Éditeur SQL, Taille du texte).',
    )
    expect(
      describeError({ code: 'field_range', field: 'editor_max_megabytes', min: 1, max: 50 }),
    ).toBe('Taille du texte : valeur attendue entre 1 et 50 Mo.')
  })

  it('tells the largest remote file in megabytes, as the preferences set it', () => {
    expect(locationMessage({ code: 'too_large', max_bytes: 1_000_000_000 }).text).toBe(
      `Le fichier dépasse ${(1000).toLocaleString('fr')} Mo, la taille permise par les préférences.`,
    )
    expect(
      describeError({ code: 'field_range', field: 'remote_max_megabytes', min: 1, max: 100_000 }),
    ).toBe(
      `Taille la plus grande : valeur attendue entre 1 et ${(100_000).toLocaleString('fr')} Mo.`,
    )
  })

  it('writes a size in megabytes, to the tenth', () => {
    expect([
      megabytes(1_000_000),
      megabytes(64_000_001),
      megabytes(1_540_000),
      megabytes(1_048_576),
    ]).toEqual(['1 Mo', '64 Mo', '1,5 Mo', '1 Mo'])
  })

  it('names the switches that a refused write needs', () => {
    expect(describeError({ code: 'write_not_allowed', kinds: ['create_table'] })).toBe(
      'Écriture refusée : CREATE TABLE n’est pas autorisé (Préférences, Protections, « Écritures autorisées »).',
    )
    expect(describeError({ code: 'write_not_allowed', kinds: ['insert', 'delete'] })).toBe(
      'Écriture refusée : INSERT, DELETE ne sont pas autorisés (Préférences, Protections, « Écritures autorisées »).',
    )
  })

  it('tells why an object must name its database, and how to go around it', () => {
    const message = describeError({
      code: 'unqualified_name',
      kinds: ['drop_table', 'truncate_table'],
    })
    expect(message).toContain('DROP TABLE, TRUNCATE TABLE doit nommer la base')
    expect(message).toContain(
      'décocher cette instruction (Préférences, Protections, « Nom de base obligatoire »)',
    )
  })

  it('tells the transactions still possible in read-only sessions', () => {
    expect(describeError({ code: 'read_write_transaction_read_only' })).toContain(
      'START TRANSACTION et BEGIN restent possibles',
    )
  })

  it('refuses the distributed transactions with their own message', () => {
    expect(describeError({ code: 'xa_transaction_unsupported' })).toContain(
      'Transactions distribuées non prises en charge par Prisme',
    )
  })

  it('names the clause that sends the rows elsewhere', () => {
    expect(describeError({ code: 'output_clause_refused', clause: 'INTO OUTFILE' })).toContain(
      'Retirer la clause INTO OUTFILE',
    )
  })

  it('introduces the answer of the target server, quoted as it is', () => {
    expect(
      describeError({
        code: 'query_failed',
        flavor: 'mariadb',
        cause: {
          source: 'server',
          number: 1146,
          sqlstate: '42S02',
          message: "Table 'nope.nope' doesn't exist",
        },
      }),
    ).toBe(
      "Le serveur MariaDB a répondu (erreur 1146, SQLSTATE 42S02) :\n\nTable 'nope.nope' doesn't exist",
    )
  })

  it('follows a message of Prisme with the text that explains it', () => {
    expect(
      describeError({
        code: 'connect',
        failure: {
          reason: 'access_denied',
          username: 'root',
          cause: {
            source: 'server',
            number: 1045,
            sqlstate: '28000',
            message: "Access denied for user 'root'@'172.17.0.1'",
          },
        },
      }),
    ).toBe(
      'Accès refusé au compte « root » : mot de passe erroné, ou compte non autorisé depuis cette machine.\n\n' +
        "Le serveur a répondu (erreur 1045, SQLSTATE 28000) :\n\nAccess denied for user 'root'@'172.17.0.1'",
    )
  })

  it('tells what to check when the TLS of a connection fails', () => {
    const connect = (failure: ConnectFailure) => describeError({ code: 'connect', failure })
    expect(connect({ reason: 'tls_unavailable', address: '127.0.0.1:3321' })).toBe(
      '127.0.0.1:3321 n’offre pas TLS, que le chiffrement choisi pour la connexion exige.',
    )
    expect(
      connect({
        reason: 'tls_certificate',
        address: 'db.example:3306',
        cause: { source: 'driver', message: 'invalid peer certificate: UnknownIssuer' },
      }),
    ).toBe(
      'Le certificat de db.example:3306 est refusé : vérifiez le certificat d’autorité de la connexion, ou le nom de l’hôte.\n\n' +
        'Le pilote de connexion a signalé :\n\ninvalid peer certificate: UnknownIssuer',
    )
  })

  it('names the engine and the driver of a failure', () => {
    expect(
      describeError({
        code: 'query_failed',
        flavor: 'sqlite',
        cause: { source: 'engine', code: '1', name: 'SQLITE_ERROR', message: 'no such table: t' },
      }),
    ).toBe('SQLite a répondu (SQLITE_ERROR, code 1) :\n\nno such table: t')
    // DuckDB names its type; its code, a name of its C interface, repeats it.
    expect(
      describeError({
        code: 'query_failed',
        flavor: 'duckdb',
        cause: {
          source: 'engine',
          code: 'DatabaseCatalog',
          name: 'Catalog Error',
          message: 'Table with name t does not exist!',
        },
      }),
    ).toBe('DuckDB a répondu (Catalog Error) :\n\nTable with name t does not exist!')
    expect(
      describeError({
        code: 'query_failed',
        flavor: 'sqlite',
        cause: { source: 'driver', message: 'Invalid column type' },
      }),
    ).toBe('Le pilote de connexion (rusqlite) a signalé :\n\nInvalid column type')
  })

  it('tells what is wrong with the databases of a connection held in files', () => {
    expect(describeError({ code: 'main_database_first' })).toBe('La base principale est requise.')
    expect(describeError({ code: 'too_many_databases', max: 10 })).toBe(
      '10 bases attachées au plus, en plus de la base principale.',
    )
    expect(describeError({ code: 'duplicate_alias', alias: 'Ventes' })).toBe(
      'Le schéma « Ventes » est donné deux fois (sans tenir compte de la casse).',
    )
    expect(describeError({ code: 'reserved_alias', alias: 'temp' })).toBe(
      'Le schéma « temp » est réservé par le moteur : choisir un autre nom.',
    )
    expect(
      describeError({
        code: 'location',
        alias: 'ventes',
        error: { code: 'already_exists', address: '/srv/v.db' },
      }),
    ).toBe(
      `Schéma « ventes » : ${flatText(locationMessage({ code: 'already_exists', address: '/srv/v.db' }))}`,
    )
    expect(
      describeError({ code: 'field_length', field: 'alias', min: 1, max: 64, length: 0 }),
    ).toBe('Schéma : entre 1 et 64 caractères, 0 reçus.')
  })

  it('tells what is wrong with the file of a database', () => {
    expect(
      describeError({
        code: 'connect',
        failure: { reason: 'file_not_found', location: 'D:\\data\\v.db' },
      }),
    ).toBe('Le fichier D:\\data\\v.db n’existe pas.')
    expect(
      describeError({
        code: 'connect',
        failure: {
          reason: 'not_a_database',
          location: '/srv/v.db',
          cause: {
            source: 'engine',
            code: '26',
            name: 'SQLITE_NOTADB',
            message: 'file is not a database',
          },
        },
      }),
    ).toBe(
      '/srv/v.db n’est pas une base de données.\n\n' +
        'Le moteur a répondu (SQLITE_NOTADB, code 26) :\n\nfile is not a database',
    )
    expect(
      describeError({
        code: 'connect',
        failure: {
          reason: 'location',
          error: {
            code: 'unreachable',
            address: 'https://example.com/v.db',
            message: '404 Not Found',
          },
        },
      }),
    ).toBe('https://example.com/v.db est injoignable :\n\n404 Not Found')
  })
})

describe('answer of PostgreSQL', () => {
  it('quotes the line of the error with its caret, then the detail and the hint, as psql', () => {
    const statement = 'SELECT 1\n\tFROM t\n\tWHERE nope = 1'
    expect(
      describeMessage(
        {
          code: 'query_failed',
          flavor: 'postgresql',
          cause: {
            source: 'engine',
            code: '42703',
            name: 'undefined_column',
            message: 'column "nope" does not exist',
            position: statement.indexOf('nope') + 1,
            detail: 'There is no column nope.',
            hint: 'Perhaps you meant to reference the column "t.note".',
          },
        },
        statement,
      ).answer?.text,
    ).toBe(
      [
        'column "nope" does not exist',
        'LINE 3: \tWHERE nope = 1',
        '        \t      ^',
        'DETAIL:  There is no column nope.',
        'HINT:  Perhaps you meant to reference the column "t.note".',
      ].join('\n'),
    )
  })

  it('counts the position in characters, and quotes no line without the statement', () => {
    const cause = {
      source: 'engine' as const,
      code: '42601',
      name: 'syntax_error',
      message: 'syntax error at or near "FORM"',
      position: 12,
    }
    expect(
      describeMessage({ code: 'query_failed', flavor: 'postgresql', cause }, 'SELECT ’é’ FORM t')
        .answer?.text,
    ).toBe('syntax error at or near "FORM"\nLINE 1: SELECT ’é’ FORM t\n                   ^')
    expect(
      describeMessage({ code: 'query_failed', flavor: 'postgresql', cause }).answer?.text,
    ).toBe('syntax error at or near "FORM"')
  })
})

describe('parts of a message', () => {
  it('keeps the answer of another program apart from the text of Prisme', () => {
    expect(
      describeMessage({
        code: 'query_failed',
        flavor: 'duckdb',
        cause: {
          source: 'engine',
          code: 'DatabaseCatalog',
          name: 'Catalog Error',
          message:
            'Table with name t does not exist!\n\nLINE 1: SELECT * FROM t\n                      ^',
        },
      }),
    ).toEqual({
      text: '',
      answer: {
        author: 'DuckDB a répondu (Catalog Error)',
        // The spaces of the engine kept, the caret under its word.
        text: 'Table with name t does not exist!\n\nLINE 1: SELECT * FROM t\n                      ^',
      },
    })
    expect(after('Prisme refuse.', quoted('Le pilote a signalé', 'x : y'))).toEqual({
      text: 'Prisme refuse.',
      answer: { author: 'Le pilote a signalé', text: 'x : y' },
    })
    expect(after('Prisme refuse.', plain('Autre phrase.'))).toEqual(
      plain('Prisme refuse.\n\nAutre phrase.'),
    )
    expect(prefixed('Origen : ', plain('base illisible.'))).toEqual(
      plain('Origen : base illisible.'),
    )
  })
})
