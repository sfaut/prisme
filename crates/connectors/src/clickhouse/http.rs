//! Requests to the HTTP interface of ClickHouse, over `reqwest`: the
//! statement in the body, its parameters in the URL, the account in headers,
//! which no log of a proxy keeps; and the errors of the server, read in the
//! text of its answers (`Exception`).
//!
//! The server names an error by the header `X-ClickHouse-Exception-Code`
//! when it fails before its first rows; after them, the status is 200
//! already: the exception ends the body, after a line `__exception__`, and
//! the connection breaks (`docs/reference/SQL-COMPARISON.md`, section 9,
//! "Errors").

use std::error::Error;
use std::io;
use std::time::Duration;

use reqwest::header::HeaderValue;
use reqwest::{Client, Response, Url};
use secrecy::ExposeSecret;

use crate::api::ServerSettings;
use crate::failure::{DriverError, EngineAnswer, FailureCause};
use crate::server::{CLIENT_NAME, CONNECT_TIMEOUT};
use crate::tls::{AuthorityError, TlsMode, client_config};

/// Code of a statement stopped (`QUERY_WAS_CANCELLED`).
const CANCELLED: u32 = 394;

/// Line that announces an exception after the first rows.
pub(super) const EXCEPTION_MARK: &[u8] = b"__exception__";

/// Header of the code of an exception told before the first rows.
const EXCEPTION_CODE: &str = "x-clickhouse-exception-code";

/// Delay an idle connection is kept for the next request: under that of the
/// server (3 seconds at least, `keep_alive_timeout`), which would close it
/// under a request.
const IDLE_CONNECTION: Duration = Duration::from_secs(2);

/// Client of a server, for one account.
#[derive(Clone)]
pub(super) struct Http {
    /// Connections to the server, shared by the clones of the client.
    client: Client,
    /// Address of the server.
    url: Url,
    /// Account.
    username: HeaderValue,
    /// Its password, never shown by the traces of `reqwest`.
    password: HeaderValue,
}

/// Why a client cannot be made from the settings of a connection.
#[derive(Debug, thiserror::Error)]
pub(super) enum SettingsError {
    /// The certificate of authority cannot be read.
    #[error(transparent)]
    Authority(#[from] AuthorityError),
    /// The host makes no address, or the account holds a line break.
    #[error("{0}")]
    Unusable(String),
    /// The library refuses its configuration.
    #[error(transparent)]
    Library(#[from] reqwest::Error),
}

impl Http {
    /// Client of the server of `settings`, whose connections open at the
    /// first request. They go straight to the server, as those of every
    /// engine: no proxy of the environment, no redirection, which would
    /// carry the password elsewhere.
    pub(super) fn new(settings: &ServerSettings) -> Result<Self, SettingsError> {
        let mut builder = Client::builder()
            .user_agent(CLIENT_NAME)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .pool_idle_timeout(IDLE_CONNECTION)
            .http1_only();
        if let Some(config) = client_config(&settings.tls)? {
            builder = builder.tls_backend_preconfigured((*config).clone());
        }
        let header = |text: &str| {
            HeaderValue::from_bytes(text.as_bytes())
                .map_err(|error| SettingsError::Unusable(error.to_string()))
        };
        let mut password = header(settings.password.expose_secret())?;
        password.set_sensitive(true);
        Ok(Self {
            client: builder.build()?,
            url: address(settings)?,
            username: header(&settings.username)?,
            password,
        })
    }

    /// Sends `sql` with `parameters`, and gives the answer once its headers
    /// are there: that of a statement that did not fail before its first
    /// rows.
    pub(super) async fn send(
        &self,
        sql: &str,
        parameters: &[(&str, String)],
    ) -> Result<Response, HttpError> {
        let mut url = self.url.clone();
        url.query_pairs_mut().extend_pairs(parameters);
        let response = self
            .client
            .post(url)
            .header("X-ClickHouse-User", &self.username)
            .header("X-ClickHouse-Key", &self.password)
            .body(sql.to_string())
            .send()
            .await?;
        let code = response
            .headers()
            .get(EXCEPTION_CODE)
            .and_then(|code| code.to_str().ok()?.parse::<u32>().ok());
        let status = response.status();
        if status.is_success() && code.is_none() {
            return Ok(response);
        }
        let body = response.bytes().await?;
        let text = String::from_utf8_lossy(&body);
        // The rows the server had ready can come before the message.
        let start = code.and_then(|code| {
            let head = format!("Code: {code}. ");
            if text.starts_with(&head) {
                return Some(0);
            }
            text.find(&format!("\n{head}")).map(|found| found + 1)
        });
        match Exception::read(&text[start.unwrap_or(0)..], sql) {
            Some(exception) => Err(HttpError::Server(Box::new(exception))),
            None => Err(HttpError::Refused {
                status: status.as_u16(),
                text: text.trim().to_string(),
            }),
        }
    }
}

/// Address of the server of `settings`.
fn address(settings: &ServerSettings) -> Result<Url, SettingsError> {
    let scheme = match settings.tls.mode {
        TlsMode::Disable => "http",
        _ => "https",
    };
    let ServerSettings { host, port, .. } = settings;
    let host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.clone()
    };
    let unusable = || SettingsError::Unusable(format!("\"{host}\" is no name of a host"));
    let url = Url::parse(&format!("{scheme}://{host}:{port}/")).map_err(|_| unusable())?;
    // A host that holds a `/`, a `?` or an `@` would be read as another part.
    let whole = url.path() == "/" && url.query().is_none() && url.fragment().is_none();
    if whole && url.username().is_empty() {
        Ok(url)
    } else {
        Err(unusable())
    }
}

/// Failure of a request.
#[derive(Debug, thiserror::Error)]
pub(crate) enum HttpError {
    /// The server answers an exception.
    #[error("{0:?}")]
    Server(Box<Exception>),
    /// The answer is not that of ClickHouse to a statement.
    #[error("HTTP {status}: {text}")]
    Refused {
        /// Status of the answer.
        status: u16,
        /// Its text.
        text: String,
    },
    /// The network, or the TLS over it.
    #[error("{0}")]
    Network(reqwest::Error),
    /// The session was ended by `Canceller::terminate`.
    #[error("the session was ended")]
    Ended,
}

impl From<reqwest::Error> for HttpError {
    /// Without the URL, whose parameters say nothing to the user.
    fn from(error: reqwest::Error) -> Self {
        Self::Network(error.without_url())
    }
}

impl HttpError {
    /// Code of the exception of the server, `None` for another failure.
    pub(super) fn code(&self) -> Option<u32> {
        match self {
            Self::Server(exception) => Some(exception.code),
            _ => None,
        }
    }

    /// Error of the system under a failure of the network.
    pub(super) fn io(&self) -> Option<&io::Error> {
        let Self::Network(error) = self else {
            return None;
        };
        let mut source = error.source();
        while let Some(error) = source {
            if let Some(mut io) = error.downcast_ref::<io::Error>() {
                // The error of a TLS handshake comes in two of them.
                while let Some(inner) = io.get_ref().and_then(|inner| inner.downcast_ref()) {
                    io = inner;
                }
                return Some(io);
            }
            source = error.source();
        }
        None
    }
}

impl DriverError for HttpError {
    fn cause(&self) -> FailureCause {
        match self {
            Self::Server(exception) => exception.cause(),
            Self::Network(error) => match self.io() {
                Some(io) => FailureCause::System {
                    message: io.to_string(),
                },
                None => FailureCause::Driver {
                    message: innermost(error),
                },
            },
            Self::Refused { .. } | Self::Ended => FailureCause::Driver {
                message: self.to_string(),
            },
        }
    }

    fn interrupted(&self) -> bool {
        matches!(self, Self::Ended) || self.code() == Some(CANCELLED)
    }

    fn not_a_database(&self) -> bool {
        false
    }
}

/// Message of the first cause of `error`: `reqwest` only tells the stage of
/// the request that failed.
fn innermost(error: &dyn Error) -> String {
    let mut error = error;
    while let Some(source) = error.source() {
        error = source;
    }
    error.to_string()
}

/// Exception of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Exception {
    /// Its code (62).
    pub code: u32,
    /// Name of the code (`SYNTAX_ERROR`).
    pub name: String,
    /// Its message, without its code, its name nor the version of the
    /// server.
    pub message: String,
    /// Character of the statement where it is, from 1.
    pub position: Option<u32>,
}

impl Exception {
    /// Reads the text `Code: 62. DB::Exception: <message>. (SYNTAX_ERROR)
    /// (version ...)` that the server answers to the statement `sql`; `None`
    /// for another text.
    pub(super) fn read(text: &str, sql: &str) -> Option<Self> {
        let (code, text) = text.trim().strip_prefix("Code: ")?.split_once(". ")?;
        let code = code.parse().ok()?;
        // The class of the exception: `DB::Exception`, `DB::NetException`.
        let text = match text.split_once(": ") {
            Some((class, rest)) if class.contains("::") && !class.contains(' ') => rest,
            _ => text,
        };
        let text = match text.rfind(" (version ") {
            Some(version) if text.ends_with(')') => &text[..version],
            _ => text,
        };
        let (message, name) = match text.rsplit_once(" (") {
            Some((message, name)) if is_name(name) => (message, &name[..name.len() - 1]),
            _ => (text, ""),
        };
        let position = (name == "SYNTAX_ERROR")
            .then(|| position(message, sql))
            .flatten();
        Some(Self {
            code,
            name: name.to_string(),
            message: message.to_string(),
            position,
        })
    }

    /// Reads the exception that ends the body of an answer after its first
    /// rows: what follows its line `__exception__`. From 26.3, a tag frames
    /// it: `<tag>`, the message, then its length and the tag again.
    pub(super) fn read_end(rest: &[u8], sql: &str) -> Option<Self> {
        // A row can hold the text of the mark too.
        rest.windows(EXCEPTION_MARK.len())
            .enumerate()
            .filter(|(_, bytes)| *bytes == EXCEPTION_MARK)
            .find_map(|(mark, bytes)| Self::read_framed(&rest[mark + bytes.len()..], sql))
    }

    /// Reads the exception that follows a mark, framed by its tag or not.
    fn read_framed(rest: &[u8], sql: &str) -> Option<Self> {
        let text = String::from_utf8_lossy(rest);
        let text = text.trim();
        if text.starts_with("Code: ") {
            return Self::read(text, sql);
        }
        let (tag, framed) = text.split_once('\n')?;
        let message = framed
            .rsplit_once(&format!(" {}", tag.trim()))
            .map_or(framed, |(message, _)| {
                message.trim_end_matches(|character: char| character.is_ascii_digit())
            });
        Self::read(message, sql)
    }

    /// The exception in its neutral form.
    fn cause(&self) -> FailureCause {
        FailureCause::Engine(Box::new(EngineAnswer {
            code: self.code.to_string(),
            name: self.name.clone(),
            message: self.message.clone(),
            position: self.position,
            detail: None,
            hint: None,
        }))
    }
}

/// Is `text` the name of a code and its closing bracket (`SYNTAX_ERROR)`)?
fn is_name(text: &str) -> bool {
    text.strip_suffix(')').is_some_and(|name| {
        !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
    })
}

/// Character of `sql`, from 1, that the message of a syntax error tells by
/// its byte, from 1 (`failed at position 15 (...)`).
fn position(message: &str, sql: &str) -> Option<u32> {
    let (_, rest) = message.split_once("failed at position ")?;
    let digits = rest
        .split(|character: char| !character.is_ascii_digit())
        .next()?;
    let byte = digits.parse::<usize>().ok()?.checked_sub(1)?;
    let before = &sql.as_bytes()[..byte.min(sql.len())];
    u32::try_from(String::from_utf8_lossy(before).chars().count() + 1).ok()
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::*;
    use crate::tls::TlsSettings;

    fn settings(host: &str, mode: TlsMode) -> ServerSettings {
        ServerSettings {
            host: host.to_string(),
            port: 8123,
            username: "app".to_string(),
            password: SecretString::from("é"),
            database_name: String::new(),
            tls: TlsSettings {
                mode,
                authority: String::new(),
            },
        }
    }

    #[test]
    fn addresses_the_server_by_its_host_alone() {
        let of = |host, mode| address(&settings(host, mode)).map(|url| url.to_string());
        assert_eq!(
            of("db.example", TlsMode::Disable).unwrap(),
            "http://db.example:8123/"
        );
        assert_eq!(of("::1", TlsMode::Require).unwrap(), "https://[::1]:8123/");
        for host in ["a/b", "x@evil", "a?b", "a b", ""] {
            assert!(of(host, TlsMode::Disable).is_err(), "{host}");
        }
        for mode in [TlsMode::Disable, TlsMode::Require, TlsMode::VerifyFull] {
            assert!(Http::new(&settings("db.example", mode)).is_ok());
        }
    }

    #[test]
    fn reads_an_exception() {
        let sql = "SELECT 'éé€' AS a, b FROM t WHERE )";
        let read = |text| Exception::read(text, sql).unwrap();
        assert_eq!(
            read(
                "Code: 62. DB::Exception: Syntax error: failed at position 39 ()): ). Unmatched parentheses: ). (SYNTAX_ERROR) (version 25.3.14.14 (official build))\n"
            ),
            Exception {
                code: 62,
                name: "SYNTAX_ERROR".to_string(),
                message: "Syntax error: failed at position 39 ()): ). Unmatched parentheses: )."
                    .to_string(),
                position: Some(35),
            }
        );
        // 26.12 leaves the version out of some answers.
        let unknown =
            read("Code: 81. DB::Exception: Database nope does not exist. (UNKNOWN_DATABASE)");
        assert_eq!(unknown.name, "UNKNOWN_DATABASE");
        assert_eq!(unknown.message, "Database nope does not exist.");
        assert_eq!(unknown.position, None);
        assert_eq!(
            Exception::read("You must use port 8123 for HTTP", sql),
            None
        );
    }

    #[test]
    fn reads_the_exception_that_follows_rows() {
        let plain = b"0\r\n__exception__\r\n__exception__\r\nCode: 394. DB::Exception: Query was cancelled. (QUERY_WAS_CANCELLED) (version 25.3.14.14 (official build))\n";
        let framed = b"\r\n__exception__\r\njsvqfhgtekvvnrfz\r\nCode: 394. DB::Exception: Query was cancelled. (QUERY_WAS_CANCELLED) (version 26.12.4.14 (official build))\n107 jsvqfhgtekvvnrfz\r\n__exception__\r\n";
        for body in [&plain[..], &framed[..]] {
            let exception = Exception::read_end(body, "").unwrap();
            assert_eq!(exception.code, CANCELLED);
            assert_eq!(exception.message, "Query was cancelled.");
            assert!(HttpError::Server(Box::new(exception)).interrupted());
        }
        assert_eq!(Exception::read_end(b"0\n1\n", ""), None);
    }
}
