# mysql_async: extended metadata of MariaDB columns

Draft of a ticket for [blackbeam/mysql_async](https://github.com/blackbeam/mysql_async/issues),
to post from the maintainer's account. Prisme gives each column a family from its type
(`docs/reference/TYPE-FAMILIES.md`); through `mysql_async`, a MariaDB `UUID`, `INET4`, `INET6` or `VECTOR`
column cannot be told from a `CHAR` or a `VARBINARY` one. A client of Prisme's own for MariaDB is
the later path (`docs/ideas/QUESTIONS.md`).

---

**Title:** Support the extended metadata of MariaDB columns (`MARIADB_CLIENT_EXTENDED_METADATA`)

### Description

MariaDB can send, in each column definition, an extended type name (`point`, `json`, `xml`…) when
the client asks for the capability `MARIADB_CLIENT_EXTENDED_METADATA`
([result set packets](https://mariadb.com/docs/server/reference/clientserver-protocol/4-server-response-packets/result-set-packets):
a `string<lenenc>` after the column name, holding keys `0x00` type and `0x01` format, each followed
by a `string<lenenc>`).

`mysql_async` 0.37.1 does not ask for it: `MysqlOpts::get_mariadb_capabilities` returns
`MARIADB_CLIENT_STMT_BULK_OPERATIONS | MARIADB_CLIENT_CACHE_METADATA | MARIADB_CLIENT_BULK_UNIT_RESULTS`,
with no option to add another. `mysql_common` 0.37.3 defines the flag
(`MariadbCapabilities::MARIADB_CLIENT_EXTENDED_METADATA`, `0x08`), but `Column::deserialize` reads
the fixed-length fields right after the column name: it has no place for the extended metadata.

Measured with `mysql_async` 0.37.1 on MariaDB 10.6.3, 12.3.3 and 13.0.2 (Docker images
`mariadb:<version>`), from `Column::column_type`, `Column::character_set` and
`Column::column_length` of `SELECT CAST(NULL AS <type>)` or of a column of that type:

| Column | Read as |
|---|---|
| `UUID` (12.3.3 and 13.0.2) | `CHAR(36)`: `MYSQL_TYPE_STRING`, a text collation |
| `INET4` (12.3.3 and 13.0.2) | `CHAR(15)`: `MYSQL_TYPE_STRING`, a text collation |
| `INET6` | `CHAR(39)`: `MYSQL_TYPE_STRING`, a text collation |
| `VECTOR(3)` (12.3.3 and 13.0.2) | `VARBINARY(12)`: a variable string, the binary collation, 12 bytes |
| `JSON` | `LONGTEXT`: a blob type, a text collation |

### Request

1. An option of `OptsBuilder` (for instance `mariadb_extended_metadata(bool)`, off by default) that
   adds `MARIADB_CLIENT_EXTENDED_METADATA` to the MariaDB capabilities.
2. In `mysql_common`, `Column` reading the extended metadata when the capability was agreed on, and
   giving it through accessors, such as `Column::extended_type() -> Option<&[u8]>` and
   `Column::extended_format() -> Option<&[u8]>`.
