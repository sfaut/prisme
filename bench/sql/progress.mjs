/**
 * Progress of a running statement on MySQL and MariaDB, as a second connection of the same account
 * reads it: what the progress bar of a query can show while the server runs it, before its first
 * row (`docs/roadmaps/DUCKDB.md`, section 7). Its results go to `docs/reference/SQL-COMPARISON.md`.
 *
 * On each of the six servers of `compose.yaml`, an account with rights on its own database only,
 * as Prisme connects, runs long statements on a table of 2,000,000 rows: a rebuild
 * (`ALTER TABLE ... FORCE`), in place then by copy, an index added, a table created from a query, a long read. Meanwhile
 * another connection of the account, open from start to end, reads every 300 ms:
 *
 * - `information_schema.PROCESSLIST`: its `STATE`, and, on MariaDB, `STAGE`, `MAX_STAGE` and
 *   `PROGRESS`;
 * - `performance_schema.events_stages_current`, the stage and its `WORK_COMPLETED` /
 *   `WORK_ESTIMATED`, when the account can read it.
 *
 * It notes too what the server enables by default: `performance_schema`, the consumers of the
 * stages, the progress columns of `PROCESSLIST`.
 *
 * From the root of the repository, the development servers started
 * (`docker compose up --detach --wait`): `node bench/sql/progress.mjs`. It prints the readings of
 * each statement, equal readings in a row written once with their count, and drops its database and
 * its account at the end.
 */

import { spawn, spawnSync } from 'node:child_process'

/**
 * Services of `compose.yaml` measured.
 */
const SERVICES = [
  'mysql-oldest',
  'mysql-lts',
  'mysql-latest',
  'mariadb-oldest',
  'mariadb-lts',
  'mariadb-latest',
]

/**
 * Database and account of the measure, created by `root` and dropped at the end.
 */
const DATABASE = 'prisme_progress'
const ACCOUNT = 'prisme_progress'
const PASSWORD = 'progress'

/**
 * Mark of the statements measured, which the readings look for in the text of the statements.
 */
const MARK = '/* prisme-progress */'

/**
 * Interval between two readings, in milliseconds.
 */
const INTERVAL_MS = 300

/**
 * Statements measured, each run alone, the table rebuilt before each one.
 */
const STATEMENTS = [
  ['rebuild', 'ALTER TABLE t FORCE'],
  ['rebuild by copy', 'ALTER TABLE t FORCE, ALGORITHM = COPY'],
  ['index added', 'ALTER TABLE t ADD INDEX by_b (b)'],
  ['table from a query', 'CREATE TABLE u AS SELECT * FROM t'],
  [
    'long read',
    "SELECT COUNT(*) FROM t x JOIN (SELECT id FROM t LIMIT 40) y WHERE x.b LIKE CONCAT('%', y.id, 'zz%')",
  ],
]

/**
 * Lines of an output, without the warning of the client about the password.
 *
 * @param {string} text Output.
 * @returns {string[]}
 */
function lines(text) {
  return text
    .split(/\r?\n/)
    .filter((line) => line !== '' && !line.includes('password on the command line'))
}

/**
 * Client of a service, with its account.
 *
 * @param {string} service Service of `compose.yaml`.
 * @param {boolean} root As `root`, else as the account of the measure.
 * @returns {string[]} Arguments of `docker`.
 */
function client(service, root) {
  return [
    'exec',
    '-i',
    `prisme-${service}`,
    service.startsWith('mysql') ? 'mysql' : 'mariadb',
    ...(root ? ['--user=root'] : [`--user=${ACCOUNT}`, `--password=${PASSWORD}`]),
    '--batch',
    '--raw',
    '--skip-column-names',
    // The mark of the statements is a comment, which the client strips by default.
    '--comments',
    ...(root ? [] : [`--database=${DATABASE}`]),
  ]
}

/**
 * Runs `text` on a service and returns its output; stops on an error.
 *
 * @param {string} service Service of `compose.yaml`.
 * @param {string} text Statements.
 * @param {boolean} [root] As `root`.
 * @returns {string} Output of the client.
 */
function sql(service, text, root = false) {
  const done = spawnSync('docker', client(service, root), { input: text, encoding: 'utf8' })
  if (done.status !== 0) {
    throw new Error(`${service}: ${lines(done.stderr).join(' ')}`)
  }
  return done.stdout.trim()
}

/**
 * Database and account of the measure.
 *
 * @param {string} service Service of `compose.yaml`.
 */
function prepare(service) {
  sql(
    service,
    `DROP DATABASE IF EXISTS ${DATABASE};
     CREATE DATABASE ${DATABASE};
     DROP USER IF EXISTS '${ACCOUNT}'@'%';
     CREATE USER '${ACCOUNT}'@'%' IDENTIFIED BY '${PASSWORD}';
     GRANT ALL ON ${DATABASE}.* TO '${ACCOUNT}'@'%';`,
    true,
  )
}

/**
 * Builds the table again: 2,000,000 rows from the products of ten digits.
 *
 * @param {string} service Service of `compose.yaml`.
 */
function table(service) {
  sql(
    service,
    `DROP TABLE IF EXISTS t, u, d;
     CREATE TABLE t (id INT PRIMARY KEY, a INT NOT NULL, b VARCHAR(40) NOT NULL);
     CREATE TABLE d (n INT);
     INSERT INTO d VALUES (0), (1), (2), (3), (4), (5), (6), (7), (8), (9);
     INSERT INTO t
       SELECT n, n % 1000, LEFT(SHA2(n, 256), 32) FROM (
         SELECT d1.n + 10 * d2.n + 100 * d3.n + 1000 * d4.n + 10000 * d5.n + 100000 * d6.n
           + 1000000 * d7.n AS n
         FROM d d1, d d2, d d3, d d4, d d5, d d6, d d7 WHERE d7.n < 2
       ) numbers;
     DROP TABLE d;`,
  )
}

/**
 * What the server enables by default.
 *
 * @param {string} service Service of `compose.yaml`.
 * @returns {string[]} Lines of the report.
 */
function defaults(service) {
  const consumers = sql(
    service,
    `SELECT CONCAT(NAME, '=', ENABLED) FROM performance_schema.setup_consumers
     WHERE NAME LIKE 'events_stages%'`,
    true,
  )
  const columns = sql(
    service,
    `SELECT IFNULL(GROUP_CONCAT(COLUMN_NAME ORDER BY ORDINAL_POSITION), 'none')
     FROM information_schema.COLUMNS
     WHERE TABLE_SCHEMA = 'information_schema' AND TABLE_NAME = 'PROCESSLIST'
       AND COLUMN_NAME IN ('STAGE', 'MAX_STAGE', 'PROGRESS')`,
    true,
  )
  return [
    `performance_schema: ${sql(service, 'SELECT @@performance_schema', true)}`,
    `stage consumers: ${consumers.replace(/\n/g, ', ') || 'none'}`,
    `progress columns of PROCESSLIST: ${columns}`,
  ]
}

/**
 * SQL of one reading of the statement marked: its line of `PROCESSLIST`, then its current stage,
 * then the mark that closes the reading. A refused query leaves its error on the standard error,
 * and the reader goes on (`--force`).
 *
 * @param {boolean} mariadb Is the server MariaDB?
 * @returns {string} Statements of the reading.
 */
function reading(mariadb) {
  const processlist = mariadb
    ? `SELECT CONCAT_WS(' ', CONCAT('[', STATE, ']'), CONCAT('stage ', STAGE, '/', MAX_STAGE),
         CONCAT(ROUND(PROGRESS, 1), '%'))
       FROM information_schema.PROCESSLIST WHERE INFO LIKE '${MARK}%'`
    : `SELECT CONCAT('[', STATE, ']') FROM information_schema.PROCESSLIST
       WHERE INFO LIKE '${MARK}%'`
  const stages = `SELECT CONCAT('stage ', SUBSTRING_INDEX(s.EVENT_NAME, '/', -1), ' ',
       IFNULL(s.WORK_COMPLETED, '?'), '/', IFNULL(s.WORK_ESTIMATED, '?'))
     FROM performance_schema.events_stages_current s
     JOIN performance_schema.threads th ON th.THREAD_ID = s.THREAD_ID
     WHERE th.PROCESSLIST_INFO LIKE '${MARK}%'`
  return `${processlist};\n${stages};\nSELECT '#reading';\n`
}

/**
 * Equal values in a row, written once with their count.
 *
 * @param {string[]} values Values.
 * @returns {string[]}
 */
function collapse(values) {
  const runs = []
  for (const value of values) {
    const last = runs.at(-1)
    if (last && last[0] === value) {
      last[1]++
    } else {
      runs.push([value, 1])
    }
  }
  return runs.map(([value, count]) => (count === 1 ? value : `${value} x${count}`))
}

/**
 * Runs a statement marked on a service, and reads its progress until it ends, through another
 * connection of the account, open until then, which runs each reading as it arrives.
 *
 * @param {string} service Service of `compose.yaml`.
 * @param {string} text Statement.
 * @returns {Promise<string[]>} Summary, refusals of the reader, then the readings.
 */
async function watch(service, text) {
  const running = spawn('docker', client(service, false), { stdio: ['pipe', 'ignore', 'pipe'] })
  let failure = ''
  running.stderr.on('data', (chunk) => (failure += chunk))
  let done = false
  running.once('exit', () => (done = true))
  const reader = spawn('docker', [...client(service, false), '--force'])
  let read = ''
  let refused = ''
  reader.stdout.on('data', (chunk) => (read += chunk))
  reader.stderr.on('data', (chunk) => (refused += chunk))
  const readerEnded = new Promise((resolve) => reader.once('exit', resolve))
  running.stdin.end(`${MARK} ${text};\n`)
  const started = Date.now()
  const mariadb = service.startsWith('mariadb')
  while (!done) {
    await new Promise((resolve) => setTimeout(resolve, INTERVAL_MS))
    if (!done) {
      reader.stdin.write(reading(mariadb))
    }
  }
  const elapsed = ((Date.now() - started) / 1000).toFixed(1)
  reader.stdin.end()
  await readerEnded
  const readings = read
    .split('#reading')
    .slice(0, -1)
    .map((block) => lines(block).join(' | ') || '-')
  const errors = lines(failure)
  // The client of MariaDB writes the statement refused before its error: the errors alone.
  const denied = [
    ...new Set(
      lines(refused)
        .filter((line) => line.startsWith('ERROR'))
        .map((line) => line.replace(/ at line \d+/, '')),
    ),
  ]
  return [
    `${elapsed} s, ${readings.length} readings${errors.length > 0 ? `, error: ${errors.join(' ')}` : ''}`,
    ...denied.map((line) => `refused: ${line}`),
    ...collapse(readings),
  ]
}

for (const service of SERVICES) {
  const version = sql(service, 'SELECT VERSION()', true)
  console.log(`\n${service} (${version})`)
  prepare(service)
  try {
    for (const line of defaults(service)) {
      console.log(`  ${line}`)
    }
    for (const [name, text] of STATEMENTS) {
      table(service)
      const [summary, ...readings] = await watch(service, text)
      console.log(`  ${name}, ${summary}:`)
      for (const line of readings) {
        console.log(`    ${line}`)
      }
    }
  } finally {
    sql(service, `DROP DATABASE IF EXISTS ${DATABASE}; DROP USER IF EXISTS '${ACCOUNT}'@'%';`, true)
  }
}
