-- Demo database of the ClickHouse development servers (`compose.yaml`),
-- loaded on their first start: `analytics`, the visits of a shop on the web,
-- with the kinds of objects and the types the navigator and the grid show
-- (docs/roadmaps/CLICKHOUSE.md, decisions 12 and 13), written for every
-- version from 25.3.

CREATE DATABASE analytics COMMENT 'Visits of a shop on the web';

CREATE TABLE analytics.countries
(
    `code` FixedString(2) COMMENT 'ISO 3166 code',
    `name` String,
    `continent` Enum8('Africa' = 1, 'America' = 2, 'Asia' = 3, 'Europe' = 4)
)
ENGINE = MergeTree
ORDER BY code
COMMENT 'Countries of the visitors';

INSERT INTO analytics.countries VALUES
    ('BE', 'Belgique', 'Europe'), ('BR', 'Brasil', 'America'), ('DE', 'Deutschland', 'Europe'),
    ('ES', 'España', 'Europe'), ('FR', 'France', 'Europe'), ('IT', 'Italia', 'Europe'),
    ('JP', '日本', 'Asia'), ('SN', 'Sénégal', 'Africa');

CREATE TABLE analytics.visits
(
    `id` UUID,
    `at` DateTime64(3, 'UTC') COMMENT 'Time of the visit' CODEC(Delta(8), ZSTD(1)),
    `day` Date MATERIALIZED toDate(at),
    `country` FixedString(2),
    `page` LowCardinality(String),
    `referrer` LowCardinality(Nullable(String)),
    `ip` IPv4 TTL toDateTime(at) + toIntervalYear(10),
    `seconds` UInt32 DEFAULT 0,
    `price` Nullable(Decimal(10, 2)) COMMENT 'Amount of the order, if one',
    `score` Float32,
    `tags` Array(String),
    `screen` Tuple(width UInt16, height UInt16),
    `extra` Map(String, String),
    `bounced` Bool ALIAS seconds < 10,
    INDEX by_page page TYPE set(100) GRANULARITY 4,
    INDEX by_referrer lower(referrer) TYPE bloom_filter(0.01) GRANULARITY 1,
    PROJECTION by_country (SELECT country, count(), sum(price) GROUP BY country),
    CONSTRAINT positive_price CHECK ifNull(price, 0) >= 0
)
ENGINE = MergeTree
PARTITION BY toYYYYMM(at)
PRIMARY KEY (country, page)
ORDER BY (country, page, at)
TTL toDateTime(at) + toIntervalYear(20)
COMMENT 'One line per page seen';

-- The daily visits, kept by a view as they arrive: a table for its rows, and
-- another view, whose rows the server keeps itself.
CREATE TABLE analytics.daily_visits
(
    `day` Date,
    `country` FixedString(2),
    `visits` UInt64,
    `sales` Decimal(38, 2)
)
ENGINE = SummingMergeTree
ORDER BY (day, country);

CREATE MATERIALIZED VIEW analytics.daily_visits_feed TO analytics.daily_visits AS
SELECT
    toDate(at) AS day,
    country,
    count() AS visits,
    CAST(sum(ifNull(price, 0)), 'Decimal(38, 2)') AS sales
FROM analytics.visits
GROUP BY day, country;

CREATE MATERIALIZED VIEW analytics.page_visitors
ENGINE = AggregatingMergeTree
ORDER BY page
AS SELECT
    page,
    uniqState(ip) AS visitors
FROM analytics.visits
GROUP BY page;

INSERT INTO analytics.visits (id, at, country, page, referrer, ip, seconds, price, score, tags, screen, extra)
SELECT
    generateUUIDv4(number),
    toDateTime64('2026-01-01 00:00:00', 3, 'UTC') + toIntervalSecond(number * 311),
    ['BE', 'BR', 'DE', 'ES', 'FR', 'FR', 'IT', 'JP', 'SN'][1 + sipHash64(number) % 9],
    ['/', '/products', '/cart', '/order', '/help'][1 + sipHash64(number, 1) % 5] AS page,
    [NULL, 'search', 'mail', 'partner'][1 + sipHash64(number, 2) % 4],
    toIPv4(toUInt32(sipHash64(number, 3) % 4000000000)),
    sipHash64(number, 4) % 600,
    if(page = '/order', toDecimal64(sipHash64(number, 5) % 50000 / 100, 2), NULL),
    toFloat32(sipHash64(number, 6) % 1000 / 1000),
    arraySlice(['new', 'mobile', 'promo'], 1, sipHash64(number, 7) % 4),
    (1280 + 160 * (sipHash64(number, 8) % 5), 720),
    map('browser', ['Firefox', 'Chrome', 'Safari'][1 + sipHash64(number, 9) % 3])
FROM numbers(100000);

CREATE VIEW analytics.sales_by_country AS
SELECT c.name AS country, sum(d.visits) AS visits, sum(d.sales) AS sales
FROM analytics.daily_visits AS d
INNER JOIN analytics.countries AS c ON c.code = d.country
GROUP BY c.name
ORDER BY sales DESC;

CREATE DICTIONARY analytics.country_names
(
    `code` String,
    `name` String DEFAULT '?'
)
PRIMARY KEY code
SOURCE(CLICKHOUSE(DB 'analytics' TABLE 'countries'))
LIFETIME(MIN 300 MAX 600)
LAYOUT(COMPLEX_KEY_HASHED())
COMMENT 'Names of the countries, read by dictGet';

CREATE FUNCTION minutes_of AS (seconds) -> intDiv(seconds, 60);

CREATE ROLE analyst;
GRANT SELECT ON analytics.* TO analyst;
