/**
 * Progress of a running statement on PostgreSQL, as a second connection of the same account reads
 * it: what the progress bar of a query can show while the server runs it, before its first row
 * (`docs/roadmaps/POSTGRESQL.md`, decision 24). The counterpart of `progress.mjs` for MySQL and
 * MariaDB; its results go to `docs/reference/SQL-COMPARISON.md`, section 3.19.
 *
 * On the two PostgreSQL servers of `compose.yaml`, an account that owns its own database only, as
 * Prisme connects, runs long statements on a table of 2,000,000 rows: the commands that have a view
 * of their progress (`CREATE INDEX`, `VACUUM`, `VACUUM FULL`, `ANALYZE`, `CLUSTER`, `COPY`), a table
 * created from a query, a long read, a sorted read, and a read blocked by the lock of another
 * session. Meanwhile another connection of the account, open from start to end, reads every
 * 300 ms:
 *
 * - `pg_stat_activity`: the state of the statement and what it waits for (`wait_event_type`,
 *   `wait_event`);
 * - each view `pg_stat_progress_*` the server has, its line of the statement, without the ids of
 *   the process, the database and the table.
 *
 * From the root of the repository, the development servers started
 * (`docker compose up --detach --wait`): `node bench/sql/progress-postgresql.mjs`. It prints the
 * readings of each statement, equal readings in a row written once with their count, and drops its
 * database and its account at the end.
 */

import { spawn, spawnSync } from 'node:child_process'

/**
 * Services of `compose.yaml` measured.
 */
const SERVICES = ['postgresql-oldest', 'postgresql-latest']

/**
 * Database and account of the measure, created by `postgres` and dropped at the end.
 */
const DATABASE = 'prisme_progress'
const ACCOUNT = 'prisme_progress'

/**
 * Mark of the statements measured, which the readings look for in the text of the statements.
 */
const MARK = '/* prisme-progress */'

/**
 * Interval between two readings, in milliseconds.
 */
const INTERVAL_MS = 300

/**
 * Statement of another session that holds a lock on the table for 3 seconds, run before the
 * statement marked `blocked`.
 */
const LOCK = 'BEGIN; LOCK TABLE t IN ACCESS EXCLUSIVE MODE; SELECT pg_sleep(3); COMMIT;'

/**
 * Statements measured, each run alone, the table rebuilt before each one.
 */
const STATEMENTS = [
  ['index created', 'CREATE INDEX by_b ON t (b)'],
  ['vacuum', 'VACUUM t'],
  ['vacuum full', 'VACUUM FULL t'],
  ['analyze', 'ANALYZE t'],
  ['cluster', 'CLUSTER t USING t_pkey'],
  ['copy to the client', 'COPY t TO STDOUT'],
  ['table from a query', 'CREATE TABLE u AS SELECT * FROM t'],
  [
    'long read',
    "SELECT count(*) FROM t x JOIN (SELECT id FROM t LIMIT 40) y ON x.b LIKE '%' || y.id || 'zz%'",
  ],
  ['sorted read', 'SELECT * FROM t ORDER BY b'],
  ['blocked', 'SELECT count(*) FROM t'],
]

/**
 * Lines of an output.
 *
 * @param {string} text Output.
 * @returns {string[]}
 */
function lines(text) {
  return text.split(/\r?\n/).filter((line) => line !== '')
}

/**
 * Client of a service, with its account.
 *
 * @param {string} service Service of `compose.yaml`.
 * @param {boolean} root As `postgres`, else as the account of the measure.
 * @returns {string[]} Arguments of `docker`.
 */
function client(service, root) {
  return [
    'exec',
    '-i',
    `prisme-${service}`,
    'psql',
    '--no-psqlrc',
    '--quiet',
    '--tuples-only',
    '--no-align',
    `--username=${root ? 'postgres' : ACCOUNT}`,
    `--dbname=${root ? 'postgres' : DATABASE}`,
  ]
}

/**
 * Runs `text` on a service and returns its output; stops on an error.
 *
 * @param {string} service Service of `compose.yaml`.
 * @param {string} text Statements.
 * @param {boolean} [root] As `postgres`.
 * @returns {string} Output of the client.
 */
function sql(service, text, root = false) {
  const done = spawnSync('docker', [...client(service, root), '--set=ON_ERROR_STOP=1'], {
    input: text,
    encoding: 'utf8',
  })
  if (done.status !== 0) {
    throw new Error(`${service}: ${lines(done.stderr).join(' ')}`)
  }
  return done.stdout.trim()
}

/**
 * Database and account of the measure: the account owns the database, and nothing else; its
 * schema `public` is the account's to write, open to all before 15, to the owner of the
 * database since.
 *
 * @param {string} service Service of `compose.yaml`.
 */
function prepare(service) {
  sql(
    service,
    `DROP DATABASE IF EXISTS ${DATABASE};
     DROP ROLE IF EXISTS ${ACCOUNT};
     CREATE ROLE ${ACCOUNT} LOGIN;
     CREATE DATABASE ${DATABASE} OWNER ${ACCOUNT};`,
    true,
  )
}

/**
 * Builds the table again: 2,000,000 rows.
 *
 * @param {string} service Service of `compose.yaml`.
 */
function table(service) {
  sql(
    service,
    `DROP TABLE IF EXISTS t, u;
     CREATE TABLE t (id int PRIMARY KEY, a int NOT NULL, b varchar(40) NOT NULL);
     INSERT INTO t SELECT n, n % 1000, left(md5(n::text), 32) FROM generate_series(0, 1999999) n;`,
  )
}

/**
 * Views of the progress the server has.
 *
 * @param {string} service Service of `compose.yaml`.
 * @returns {string[]}
 */
function progressViews(service) {
  return lines(
    sql(
      service,
      `SELECT viewname FROM pg_views
       WHERE schemaname = 'pg_catalog' AND viewname LIKE 'pg_stat_progress%' ORDER BY 1`,
      true,
    ),
  )
}

/**
 * SQL of one reading of the statement marked: its line of `pg_stat_activity`, its line of each
 * view of the progress, then the mark that closes the reading.
 *
 * @param {string[]} views Views of the progress of the server.
 * @returns {string} Statements of the reading.
 */
function reading(views) {
  const marked = `a.query LIKE '${MARK}%' AND a.pid <> pg_backend_pid()`
  const activity = `SELECT concat_ws(' ', '[' || a.state || ']',
       a.wait_event_type || ': ' || a.wait_event)
     FROM pg_stat_activity a WHERE ${marked};`
  const progress = views.map(
    (view) => `SELECT '${view.replace('pg_stat_progress_', '')} '
       || (to_jsonb(p) - 'pid' - 'datid' - 'datname' - 'relid')::text
     FROM ${view} p JOIN pg_stat_activity a ON a.pid = p.pid WHERE ${marked};`,
  )
  return `${activity}\n${progress.join('\n')}\nSELECT '#reading';\n`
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
 * @param {string[]} views Views of the progress of the server.
 * @param {boolean} blocked Does another session lock the table first?
 * @returns {Promise<string[]>} Summary, refusals of the reader, then the readings.
 */
async function watch(service, text, views, blocked) {
  const locker = blocked
    ? spawn('docker', [...client(service, true), `--dbname=${DATABASE}`], {
        stdio: ['pipe', 'ignore', 'ignore'],
      })
    : null
  const lockerEnded = locker ? new Promise((resolve) => locker.once('exit', resolve)) : null
  if (locker) {
    locker.stdin.end(`${LOCK}\n`)
    await new Promise((resolve) => setTimeout(resolve, 500))
  }
  const running = spawn('docker', client(service, false), { stdio: ['pipe', 'ignore', 'pipe'] })
  let failure = ''
  running.stderr.on('data', (chunk) => (failure += chunk))
  let done = false
  running.once('exit', () => (done = true))
  const reader = spawn('docker', client(service, false))
  let read = ''
  let refused = ''
  reader.stdout.on('data', (chunk) => (read += chunk))
  reader.stderr.on('data', (chunk) => (refused += chunk))
  const readerEnded = new Promise((resolve) => reader.once('exit', resolve))
  running.stdin.end(`${MARK} ${text};\n`)
  const started = Date.now()
  while (!done) {
    await new Promise((resolve) => setTimeout(resolve, INTERVAL_MS))
    if (!done) {
      reader.stdin.write(reading(views))
    }
  }
  const elapsed = ((Date.now() - started) / 1000).toFixed(1)
  reader.stdin.end()
  await readerEnded
  await lockerEnded
  const readings = read
    .split('#reading')
    .slice(0, -1)
    .map((block) => lines(block).join(' | ') || '-')
  const errors = lines(failure)
  const denied = [...new Set(lines(refused).filter((line) => line.includes('ERROR')))]
  return [
    `${elapsed} s, ${readings.length} readings${errors.length > 0 ? `, error: ${errors.join(' ')}` : ''}`,
    ...denied.map((line) => `refused: ${line}`),
    ...collapse(readings),
  ]
}

for (const service of SERVICES) {
  const version = sql(service, 'SHOW server_version', true)
  console.log(`\n${service} (${version})`)
  prepare(service)
  try {
    const views = progressViews(service)
    console.log(`  views: ${views.join(', ')}`)
    for (const [name, text] of STATEMENTS) {
      table(service)
      const [summary, ...readings] = await watch(service, text, views, name === 'blocked')
      console.log(`  ${name}, ${summary}:`)
      for (const line of readings) {
        console.log(`    ${line}`)
      }
    }
  } finally {
    sql(service, `DROP DATABASE IF EXISTS ${DATABASE}; DROP ROLE IF EXISTS ${ACCOUNT};`, true)
  }
}
