//! Prototype of the way (a) of `docs/roadmaps/CLICKHOUSE.md`, decision 3: a
//! client of the HTTP interface over `reqwest`. The statement goes in the
//! body, the settings in the parameters of the URL, the account in headers.

use reqwest::{Client, Response};

/// Answer of the server to a statement, read whole.
pub struct Answer {
    /// HTTP status.
    pub status: u16,
    /// Headers whose name starts with `x-clickhouse-`, that prefix removed.
    pub headers: Vec<(String, String)>,
    /// Body, or what came of it before the connection failed.
    pub body: Vec<u8>,
    /// Failure of the transfer after the headers.
    pub broken: Option<String>,
}

impl Answer {
    /// Body as text, on one line, cut at `length` characters.
    pub fn text(&self, length: usize) -> String {
        let text = String::from_utf8_lossy(&self.body);
        let line = text.trim_end().replace('\n', "⏎");
        line.chars().take(length).collect()
    }

    /// Value of the header `x-clickhouse-<name>`.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Client of one server, for one account.
#[derive(Clone)]
pub struct Http {
    client: Client,
    url: String,
    user: String,
    password: String,
}

impl Http {
    /// Client of the server at `url`, for the account `user`.
    pub fn new(url: &str, user: &str, password: &str) -> Self {
        Self {
            client: Client::new(),
            url: url.to_string(),
            user: user.to_string(),
            password: password.to_string(),
        }
    }

    /// The same account, through `client` and at `url`.
    pub fn through(&self, client: Client, url: &str) -> Self {
        Self {
            client,
            url: url.to_string(),
            ..self.clone()
        }
    }

    /// Sends `sql` with the parameters `parameters`, and returns the answer
    /// once its headers are there.
    pub async fn send(
        &self,
        sql: &str,
        parameters: &[(&str, &str)],
    ) -> Result<Response, reqwest::Error> {
        // reqwest without its feature `query`: the parameters are encoded here.
        let query: Vec<String> = parameters
            .iter()
            .map(|(name, value)| format!("{name}={}", encode(value)))
            .collect();
        self.client
            .post(format!("{}/?{}", self.url, query.join("&")))
            .header("X-ClickHouse-User", &self.user)
            .header("X-ClickHouse-Key", &self.password)
            .body(sql.to_string())
            .send()
            .await
    }

    /// Runs `sql` with the parameters `parameters`, and reads its answer
    /// whole.
    pub async fn run(&self, sql: &str, parameters: &[(&str, &str)]) -> Answer {
        let mut response = match self.send(sql, parameters).await {
            Ok(response) => response,
            Err(error) => {
                return Answer {
                    status: 0,
                    headers: Vec::new(),
                    body: Vec::new(),
                    broken: Some(format!("{error:?}")),
                };
            }
        };
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                let name = name.as_str().strip_prefix("x-clickhouse-")?;
                Some((name.to_string(), value.to_str().ok()?.to_string()))
            })
            .collect();
        let mut body = Vec::new();
        let broken = loop {
            match response.chunk().await {
                Ok(Some(chunk)) => body.extend_from_slice(&chunk),
                Ok(None) => break None,
                Err(error) => break Some(format!("{error:?}")),
            }
        };
        Answer {
            status,
            headers,
            body,
            broken,
        }
    }
}

/// `text` in the form of a parameter of a URL.
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}
