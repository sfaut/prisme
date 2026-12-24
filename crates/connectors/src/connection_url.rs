//! Connection URLs of the servers (`postgresql://app@db.example:5432/shop`,
//! `mysql://root@localhost/shop?ssl-mode=REQUIRED`), read into the fields of
//! a connection (`docs/roadmaps/POSTGRESQL.md`, decision 12). The engine comes
//! from the scheme, its default port, its schemes and its parameter of TLS
//! from the rules of its driver (`ServerRules`): the reading itself is the
//! same for every engine.
//!
//! What the settings of Prisme cannot hold (another parameter, a value of
//! TLS without its mode) is never dropped in silence: its name comes back in
//! `ConnectionUrl::ignored`, without its value, which may be a secret
//! (`password=` of libpq).

use percent_encoding::percent_decode_str;
use secrecy::SecretString;
use url::Url;

use crate::api::{Engine, ServerRules};
use crate::drivers;
use crate::tls::TlsMode;

/// Fields of a connection read from its URL.
#[derive(Debug)]
pub struct ConnectionUrl {
    /// Engine of the scheme.
    pub engine: Engine,
    /// Host, without the brackets of an IPv6 address; empty when the URL
    /// gives none.
    pub host: String,
    /// Port of the URL, else the default port of the engine.
    pub port: u16,
    /// Account, decoded; empty when the URL gives none.
    pub username: String,
    /// Password, decoded; empty when the URL gives none.
    pub password: SecretString,
    /// Database, decoded; empty when the URL gives none.
    pub database_name: String,
    /// TLS of the parameter of the engine, else the default mode.
    pub tls_mode: TlsMode,
    /// Names of the parameters that the settings cannot hold, in their
    /// order, once each.
    pub ignored: Vec<String>,
}

/// Why a URL cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UrlError {
    /// Not a URL (several hosts, a port that is not a number...).
    #[error("the text is not a connection URL: {0}")]
    Unreadable(String),
    /// A scheme that no engine of servers takes.
    #[error("no engine of servers takes the scheme `{0}`")]
    UnknownScheme(String),
}

/// Reads the connection URL `text`, trimmed.
///
/// # Errors
///
/// `Unreadable` for a text that is not a URL, `UnknownScheme` for a scheme
/// that no engine of servers takes.
pub fn read(text: &str) -> Result<ConnectionUrl, UrlError> {
    let url = Url::parse(text.trim()).map_err(|error| UrlError::Unreadable(error.to_string()))?;
    let scheme = url.scheme().to_ascii_lowercase();
    let (engine, rules) = Engine::ALL
        .into_iter()
        .find_map(|engine| {
            let rules = drivers::of(engine).capabilities().server?;
            rules
                .url_schemes
                .contains(&scheme)
                .then_some((engine, rules))
        })
        .ok_or_else(|| UrlError::UnknownScheme(scheme.clone()))?;
    let host = url.host_str().unwrap_or_default();
    let host = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(host);
    let (tls_mode, ignored) = parameters(&url, &rules);
    Ok(ConnectionUrl {
        engine,
        host: host.to_string(),
        port: url.port().unwrap_or_else(|| rules.port_of(tls_mode)),
        username: decoded(url.username()),
        password: SecretString::from(decoded(url.password().unwrap_or_default())),
        database_name: decoded(url.path().trim_start_matches('/')),
        tls_mode,
        ignored,
    })
}

/// TLS mode of the parameters of `url`, by the parameter of the engine
/// (`ServerRules::url_tls_parameters`), and the names of the parameters the
/// settings cannot hold.
fn parameters(url: &Url, rules: &ServerRules) -> (TlsMode, Vec<String>) {
    let mut tls_mode = rules.default_tls_mode;
    let mut ignored: Vec<String> = Vec::new();
    for (name, value) in url.query_pairs() {
        let mode = rules
            .url_tls_parameters
            .iter()
            .any(|parameter| name.eq_ignore_ascii_case(parameter))
            .then(|| {
                rules
                    .url_tls_values
                    .iter()
                    .find(|known| known.value.eq_ignore_ascii_case(&value))
            })
            .flatten();
        match mode {
            Some(known) => tls_mode = known.mode,
            None if !ignored.iter().any(|other| *other == name) => ignored.push(name.into_owned()),
            None => {}
        }
    }
    (tls_mode, ignored)
}

/// Text of a part of a URL, its `%XX` decoded (UTF-8, an invalid sequence
/// replaced).
fn decoded(part: &str) -> String {
    percent_decode_str(part).decode_utf8_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    #[test]
    fn reads_a_url_of_postgresql() {
        let url = read(" postgresql://app:p%40ss@db.example:5433/sh%C3%B4p?sslmode=verify-full ")
            .unwrap();
        assert_eq!(url.engine, Engine::Postgresql);
        assert_eq!(
            (
                url.host.as_str(),
                url.port,
                url.username.as_str(),
                url.password.expose_secret(),
                url.database_name.as_str(),
                url.tls_mode,
            ),
            (
                "db.example",
                5433,
                "app",
                "p@ss",
                "shôp",
                TlsMode::VerifyFull
            )
        );
        assert!(url.ignored.is_empty());
    }

    #[test]
    fn takes_the_default_port_and_mode_of_the_engine() {
        let url = read("postgresql://[::1]").unwrap();
        assert_eq!(
            (url.host.as_str(), url.port, url.tls_mode),
            ("::1", 5432, TlsMode::Prefer)
        );
        let url = read("MySQL://root@localhost/shop?ssl-mode=REQUIRED").unwrap();
        assert_eq!(
            (
                url.engine,
                url.port,
                url.tls_mode,
                url.database_name.as_str()
            ),
            (Engine::Mysql, 3306, TlsMode::Require, "shop")
        );
        assert_eq!(read("mariadb://h").unwrap().engine, Engine::Mysql);
        // The short scheme of libpq is not read: the full name of the engine only.
        assert_eq!(
            read("postgres://h").unwrap_err(),
            UrlError::UnknownScheme("postgres".to_string())
        );
    }

    #[test]
    fn reads_a_url_of_clickhouse() {
        let read_mode = |text: &str| {
            let url = read(text).unwrap();
            assert_eq!(url.engine, Engine::Clickhouse, "{text}");
            (url.port, url.tls_mode, url.ignored)
        };
        let clear = (8123, TlsMode::Disable, Vec::new());
        assert_eq!(read_mode("clickhouse://default@h/analytics"), clear);
        assert_eq!(read_mode("clickhouse://h?secure=false"), clear);
        // TLS has a port of its own.
        let checked = (8443, TlsMode::VerifyFull, Vec::new());
        for parameter in ["secure", "s", "secure=true", "secure=1"] {
            assert_eq!(
                read_mode(&format!("clickhouse://h/db?{parameter}")),
                checked,
                "{parameter}"
            );
        }
        // The port written is kept, even that of the native protocol, which
        // the server refuses with the port to use.
        assert_eq!(read_mode("clickhouse://h:9000/db").0, 9000);
        assert_eq!(
            read_mode("clickhouse://h?secure=maybe&connect_timeout=5"),
            (
                8123,
                TlsMode::Disable,
                vec!["secure".to_string(), "connect_timeout".to_string()]
            )
        );
    }

    #[test]
    fn gives_the_port_of_the_mode_when_tls_has_its_own() {
        let rules = |engine| drivers::of(engine).capabilities().server.unwrap();
        assert_eq!(rules(Engine::Mysql).port_of(TlsMode::VerifyFull), 3306);
        let clickhouse = rules(Engine::Clickhouse);
        assert_eq!(clickhouse.port_of(TlsMode::Disable), 8123);
        assert_eq!(clickhouse.port_of(TlsMode::Require), 8443);
    }

    #[test]
    fn names_the_parameters_it_cannot_hold_without_their_value() {
        let url = read(
            "postgresql://h/db?sslmode=allow&connect_timeout=5&password=secret&connect_timeout=9",
        )
        .unwrap();
        assert_eq!(url.tls_mode, TlsMode::Prefer);
        assert_eq!(url.ignored, ["sslmode", "connect_timeout", "password"]);
    }

    #[test]
    fn refuses_what_is_no_url_of_a_server() {
        assert!(matches!(
            read("db.example:5432"),
            Err(UrlError::UnknownScheme(_))
        ));
        assert_eq!(
            read("sqlite:///D:/data/v.db").unwrap_err(),
            UrlError::UnknownScheme("sqlite".to_string())
        );
        assert!(matches!(
            read("postgresql://h1:5432,h2:5432/db"),
            Err(UrlError::Unreadable(_))
        ));
        assert!(matches!(read("not a url"), Err(UrlError::Unreadable(_))));
    }
}
