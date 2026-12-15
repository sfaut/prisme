# mysql_async: connection attributes lost over TLS

Draft of a ticket for [blackbeam/mysql_async](https://github.com/blackbeam/mysql_async/issues),
to post from the maintainer's account. Prisme sends `program_name = Prisme` in the attributes of
each MySQL connection (`crates/connectors/src/mysql/driver.rs`); over TLS the server does not
receive it, and `crates/connectors/src/mysql/tests.rs` checks it on connections in clear only.

---

**Title:** `connect_attributes` are not received by the server when the connection uses TLS

### Description

With `OptsBuilder::connect_attributes` set, a connection in clear sends the attributes, and
`performance_schema.session_connect_attrs` lists them. The same connection with `ssl_opts` set
lists none. Measured with `mysql_async` 0.37.1 (features `default-rustls`) on MySQL 8.0.11,
9.7.4 and 26.10.0 (Docker images `mysql:<version>`, TLS on with their own certificates):

```rust
use std::collections::HashMap;

use mysql_async::prelude::Queryable;
use mysql_async::{Conn, OptsBuilder, SslOpts};

#[tokio::main]
async fn main() -> mysql_async::Result<()> {
    for tls in [None, Some(SslOpts::default().with_danger_accept_invalid_certs(true))] {
        let secured = tls.is_some();
        let options = OptsBuilder::default()
            .ip_or_hostname("127.0.0.1")
            .tcp_port(3306)
            .user(Some("root"))
            .connect_attributes(HashMap::from([(
                "program_name".to_string(),
                "demo".to_string(),
            )]))
            .ssl_opts(tls);
        let mut connection = Conn::new(options).await?;
        let names: Option<Option<String>> = connection
            .query_first(
                "SELECT GROUP_CONCAT(ATTR_NAME) FROM performance_schema.session_connect_attrs \
                 WHERE PROCESSLIST_ID = CONNECTION_ID()",
            )
            .await?;
        println!("TLS {secured}: {names:?}");
        connection.disconnect().await?;
    }
    Ok(())
}
```

Output:

```
TLS false: Some(Some("program_name"))
TLS true: Some(None)
```

The `mysql` client of the same servers sends its attributes over TLS (`--ssl-mode=REQUIRED`):
`session_connect_attrs` lists `_client_name`, `program_name` and the others.

`HandshakeResponse::new` (`mysql_common` 0.37.3) adds `CLIENT_CONNECT_ATTRS` to the capabilities
when attributes are given, but the `SslRequest` sent before the TLS handshake
(`Conn::switch_to_ssl_if_needed`) carries `self.inner.capabilities`, which do not have that flag.
