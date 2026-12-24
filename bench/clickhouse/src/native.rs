//! Prototype of the way (b) of `docs/roadmaps/CLICKHOUSE.md`, decision 3: a
//! client of the native protocol over TCP. It asks the revision 54429, the
//! first whose settings go as text, and decodes the types that the measure of
//! the times reads; the others are reported by their name.
//!
//! Protocol: <https://clickhouse.com/docs/native-protocol/basics>.

use std::io::{Error, ErrorKind, Result};

use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

/// Revision of the protocol asked.
const REVISION: u64 = 54429;

/// Connection to a server.
pub struct Native {
    stream: BufReader<TcpStream>,
    /// Name, version and revision of the server.
    pub server: String,
}

/// What the server sends about a statement.
pub enum Packet {
    /// Block of rows: names and types of the columns, cells column by column.
    Data(Vec<(String, String)>, Vec<Vec<Option<String>>>),
    /// Error: code, name, message.
    Exception(i32, String, String),
    /// Rows, bytes, and total of the rows to read, since the last one.
    Progress(u64, u64, u64),
    /// Other packet, by its number.
    Other(u64),
    /// End of the statement.
    End,
}

/// Appends `value` as a variable length integer.
fn put_number(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

/// Appends `text` with its length.
fn put_text(out: &mut Vec<u8>, text: &str) {
    put_number(out, text.len() as u64);
    out.extend_from_slice(text.as_bytes());
}

impl Native {
    /// Opens a connection and greets the server.
    pub async fn open(address: &str, user: &str, password: &str) -> Result<Self> {
        let stream = TcpStream::connect(address).await?;
        stream.set_nodelay(true)?;
        let mut this = Self {
            stream: BufReader::with_capacity(1 << 20, stream),
            server: String::new(),
        };
        let mut hello = Vec::new();
        put_number(&mut hello, 0);
        put_text(&mut hello, "Prisme");
        for number in [1, 0, REVISION] {
            put_number(&mut hello, number);
        }
        for text in ["default", user, password] {
            put_text(&mut hello, text);
        }
        this.stream.get_mut().write_all(&hello).await?;
        match this.number().await? {
            0 => {}
            2 => {
                let (code, name, message) = this.exception().await?;
                return Err(Error::other(format!("{code} {name}: {message}")));
            }
            other => return Err(unexpected(other)),
        }
        let name = this.text().await?;
        let (major, minor) = (this.number().await?, this.number().await?);
        let revision = this.number().await?;
        let zone = this.text().await?;
        this.text().await?;
        let patch = this.number().await?;
        this.server = format!("{name} {major}.{minor}.{patch} revision {revision} zone {zone}");
        Ok(this)
    }

    /// Sends the statement `sql`, with the settings `settings`.
    pub async fn query(&mut self, sql: &str, settings: &[(&str, &str)]) -> Result<()> {
        let mut out = Vec::new();
        put_number(&mut out, 1);
        put_text(&mut out, "");
        // Client: first statement, over TCP.
        out.push(1);
        for text in ["", "", "0.0.0.0:0"] {
            put_text(&mut out, text);
        }
        out.push(1);
        for text in ["", "", "Prisme"] {
            put_text(&mut out, text);
        }
        for number in [1, 0, REVISION] {
            put_number(&mut out, number);
        }
        put_text(&mut out, "");
        put_number(&mut out, 0);
        for (name, value) in settings {
            put_text(&mut out, name);
            put_number(&mut out, 1);
            put_text(&mut out, value);
        }
        put_text(&mut out, "");
        // Whole statement, without compression.
        put_number(&mut out, 2);
        put_number(&mut out, 0);
        put_text(&mut out, sql);
        // Empty block: no data beside the statement.
        put_number(&mut out, 2);
        put_text(&mut out, "");
        out.extend_from_slice(&[1, 0, 2, 0xff, 0xff, 0xff, 0xff, 0, 0, 0]);
        self.stream.get_mut().write_all(&out).await
    }

    /// Asks the server to stop the running statement.
    pub async fn cancel(&mut self) -> Result<()> {
        self.stream.get_mut().write_all(&[3]).await
    }

    /// Reads the next packet.
    pub async fn packet(&mut self) -> Result<Packet> {
        match self.number().await? {
            1 | 7 | 8 => self.block().await,
            2 => {
                let (code, name, message) = self.exception().await?;
                Ok(Packet::Exception(code, name, message))
            }
            3 => {
                let read = (
                    self.number().await?,
                    self.number().await?,
                    self.number().await?,
                );
                self.number().await?;
                self.number().await?;
                Ok(Packet::Progress(read.0, read.1, read.2))
            }
            5 => Ok(Packet::End),
            6 => {
                for _ in 0..3 {
                    self.number().await?;
                }
                self.stream.read_u8().await?;
                self.number().await?;
                self.stream.read_u8().await?;
                Ok(Packet::Other(6))
            }
            11 => {
                self.text().await?;
                self.text().await?;
                Ok(Packet::Other(11))
            }
            other => Err(unexpected(other)),
        }
    }

    async fn block(&mut self) -> Result<Packet> {
        self.text().await?;
        loop {
            match self.number().await? {
                0 => break,
                1 => drop(self.stream.read_u8().await?),
                _ => drop(self.stream.read_i32_le().await?),
            }
        }
        let (width, rows) = (self.number().await?, self.number().await? as usize);
        let (mut columns, mut cells) = (Vec::new(), Vec::new());
        for _ in 0..width {
            let (name, kind) = (self.text().await?, self.text().await?);
            if rows > 0 {
                cells.push(self.column(&kind, rows).await?);
            }
            columns.push((name, kind));
        }
        Ok(Packet::Data(columns, cells))
    }

    /// Cells of a column of type `kind`, as text.
    async fn column(&mut self, kind: &str, rows: usize) -> Result<Vec<Option<String>>> {
        if let Some(inner) = kind
            .strip_prefix("Nullable(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            let mut nulls = vec![0; rows];
            self.stream.read_exact(&mut nulls).await?;
            let mut cells = Box::pin(self.column(inner, rows)).await?;
            for (cell, null) in cells.iter_mut().zip(nulls) {
                if null != 0 {
                    *cell = None;
                }
            }
            return Ok(cells);
        }
        let mut cells = Vec::with_capacity(rows);
        if kind == "String" {
            for _ in 0..rows {
                cells.push(Some(self.text().await?));
            }
            return Ok(cells);
        }
        // The name of the zone comes with the type on some versions.
        let kind = kind.split('(').next().unwrap_or(kind);
        let width = match kind {
            "UInt8" => 1,
            "Date" => 2,
            "DateTime" => 4,
            "UInt64" | "Float64" => 8,
            _ => {
                return Err(Error::new(
                    ErrorKind::Unsupported,
                    format!("no decoder for {kind}"),
                ));
            }
        };
        let mut bytes = vec![0; rows * width];
        self.stream.read_exact(&mut bytes).await?;
        for value in bytes.chunks_exact(width) {
            let mut wide = [0; 8];
            wide[..width].copy_from_slice(value);
            let number = u64::from_le_bytes(wide);
            cells.push(Some(match kind {
                "Float64" => f64::from_bits(number).to_string(),
                "Date" => day(number as i64),
                "DateTime" => date_time(number),
                _ => number.to_string(),
            }));
        }
        Ok(cells)
    }

    async fn exception(&mut self) -> Result<(i32, String, String)> {
        let code = self.stream.read_i32_le().await?;
        let (name, message) = (self.text().await?, self.text().await?);
        self.text().await?;
        self.stream.read_u8().await?;
        Ok((code, name, message))
    }

    async fn number(&mut self) -> Result<u64> {
        let (mut value, mut shift) = (0, 0);
        loop {
            let byte = self.stream.read_u8().await?;
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Ok(value);
            }
            shift += 7;
        }
    }

    async fn text(&mut self) -> Result<String> {
        let length = self.number().await? as usize;
        let mut bytes = vec![0; length];
        self.stream.read_exact(&mut bytes).await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// Failure of a packet the prototype does not read.
fn unexpected(packet: u64) -> Error {
    Error::other(format!("unexpected packet {packet}"))
}

/// Date and time, in UTC, `seconds` after 1970-01-01.
pub fn date_time(seconds: u64) -> String {
    let date = day((seconds / 86400) as i64);
    let (hours, minutes) = (seconds / 3600 % 24, seconds / 60 % 60);
    format!("{date} {hours:02}:{minutes:02}:{:02}", seconds % 60)
}

/// Date of the day `days` after 1970-01-01.
fn day(days: i64) -> String {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{date:02}")
}
