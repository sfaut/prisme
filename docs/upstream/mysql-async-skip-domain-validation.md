# mysql_async: `with_danger_skip_domain_validation` refuses a certificate for its name

Draft of a ticket for [blackbeam/mysql_async](https://github.com/blackbeam/mysql_async/issues),
to post from the maintainer's account. Prisme gives the mode `verify-ca` of a MySQL connection
through this option (`crates/connectors/src/mysql/driver.rs`): until it is fixed, `verify-ca`
checks the name of the server as `verify-full` does, and refuses the certificates MySQL makes for
itself, which carry no name.

---

**Title:** `with_danger_skip_domain_validation(true)` still refuses a certificate not valid for the name (rustls 0.23.49)

### Description

With the root certificate of the server given and `with_danger_skip_domain_validation(true)`,
the connection should accept a certificate signed by that root whatever its name. Measured with
`mysql_async` 0.37.1 (features `default-rustls`, `rustls` 0.23.49) on MySQL 9.7.4 (Docker image
`mysql:9.7.4`, TLS on with the certificates it makes at its first start: the server certificate
`CN=MySQL_Server_9.7.4_Auto_Generated_Server_Certificate`, without extensions, signed by
`/var/lib/mysql/ca.pem`, copied to `ca.pem`):

```rust
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, OptsBuilder, SslOpts};

#[tokio::main]
async fn main() {
    let authority = std::fs::read("ca.pem").unwrap();
    let tls = SslOpts::default()
        .with_root_certs(vec![authority.into()])
        .with_disable_built_in_roots(true)
        .with_danger_skip_domain_validation(true);
    let options = OptsBuilder::default()
        .ip_or_hostname("127.0.0.1")
        .tcp_port(3306)
        .user(Some("root"))
        .ssl_opts(tls);
    match Conn::new(options).await {
        Ok(mut connection) => {
            let one: Option<u8> = connection.query_first("SELECT 1").await.unwrap();
            println!("connected: {one:?}");
        }
        Err(error) => println!("{error}"),
    }
}
```

Output:

```
Input/output error: Input/output error: invalid peer certificate: certificate not valid for name "127.0.0.1"; certificate is not valid for any names (according to its subjectAltName extension)
```

`DangerousVerifier::verify_server_cert` (`src/io/tls/rustls_io.rs`) skips the error when
`e.to_string().contains("NotValidForName")`. `rustls` 0.23.49 returns
`CertificateError::NotValidForNameContext`, whose text is `certificate not valid for name ...`:
the test does not match it. Matching the variants (`NotValidForName` and
`NotValidForNameContext` of `rustls::Error::InvalidCertificate`) instead of the text would not
depend on it.
