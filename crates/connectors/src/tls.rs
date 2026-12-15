//! TLS of the connections to a server (`docs/ROADMAP-POSTGRESQL.md`,
//! decision 11): how a connection protects itself (`TlsMode`, the modes of
//! libpq, which MySQL's `--ssl-mode` shares), and the certificate of
//! authority that checks the server (`TlsSettings::authority`). Every server
//! engine reads the same settings, and their failures take the same forms
//! (`ConnectFailure::TlsUnavailable`, `TlsCertificate`, `TlsRequired`).
//!
//! The certificate of authority is kept as text (PEM), in the settings of the
//! connection: a certificate is public, and the text follows the connection
//! from one machine to another, where a path would not.

use std::io;

use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How a connection to a server uses TLS.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum TlsMode {
    /// Never: the connection goes in clear.
    Disable,
    /// When the server offers it, without checking its certificate; in
    /// clear otherwise.
    #[default]
    Prefer,
    /// Always, without checking the certificate of the server: protects
    /// from listening, not from a server that takes the place of the real
    /// one.
    Require,
    /// Always, the certificate of the server signed by a known authority,
    /// whatever the name it carries.
    VerifyCa,
    /// Always, the certificate of the server signed by a known authority,
    /// and given to the name of the host.
    VerifyFull,
}

impl TlsMode {
    /// Every mode, from the weakest to the strongest.
    pub const ALL: [Self; 5] = [
        Self::Disable,
        Self::Prefer,
        Self::Require,
        Self::VerifyCa,
        Self::VerifyFull,
    ];

    /// Key of the mode, as the internal database stores it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Disable => "disable",
            Self::Prefer => "prefer",
            Self::Require => "require",
            Self::VerifyCa => "verify_ca",
            Self::VerifyFull => "verify_full",
        }
    }

    /// The mode of key `key`; `None` for an unknown key.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.key() == key)
    }

    /// Does the mode check the certificate of the server?
    pub fn verifies(self) -> bool {
        matches!(self, Self::VerifyCa | Self::VerifyFull)
    }
}

/// TLS settings of the connections to a server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TlsSettings {
    /// How the connections use TLS.
    pub mode: TlsMode,
    /// Certificates of the authorities that check the server, as PEM text,
    /// in place of the authorities known to Prisme; empty, those.
    pub authority: String,
}

/// Why the text of a certificate of authority is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AuthorityError {
    /// The text holds no certificate (`-----BEGIN CERTIFICATE-----`).
    #[error("the text holds no certificate in PEM form")]
    NoCertificate,
    /// A certificate of the text cannot be read.
    #[error("a certificate cannot be read: {0}")]
    Unreadable(String),
}

/// Certificates of the PEM text `authority`, in their order.
///
/// # Errors
///
/// Fails when the text holds no certificate, or one that cannot be read.
pub fn authority_certificates(
    authority: &str,
) -> Result<Vec<CertificateDer<'static>>, AuthorityError> {
    let certificates = CertificateDer::pem_slice_iter(authority.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| AuthorityError::Unreadable(error.to_string()))?;
    if certificates.is_empty() {
        return Err(AuthorityError::NoCertificate);
    }
    Ok(certificates)
}

/// Refusal of the certificate of the server that stopped a TLS handshake,
/// when the error of the network `error` is one: the TLS library gives it
/// to the stream of the connection, which returns it as an error of the
/// network. `None` for any other error.
pub(crate) fn refused_certificate(error: &io::Error) -> Option<&rustls::Error> {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .filter(|tls| matches!(tls, rustls::Error::InvalidCertificate(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A certificate of authority, self-signed, made for these tests.
    const AUTHORITY: &str = include_str!("../../../tests/fixtures/tls/authority.pem");

    #[test]
    fn keeps_the_key_of_each_mode() {
        for mode in TlsMode::ALL {
            assert_eq!(TlsMode::from_key(mode.key()), Some(mode));
        }
        assert_eq!(TlsMode::from_key("verify-full"), None);
        assert_eq!(TlsMode::default(), TlsMode::Prefer);
    }

    #[test]
    fn tells_a_refused_certificate_from_another_error() {
        let refused = io::Error::new(
            io::ErrorKind::InvalidData,
            rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer),
        );
        assert!(refused_certificate(&refused).is_some());
        let other = io::Error::new(io::ErrorKind::InvalidData, rustls::Error::DecryptError);
        assert!(refused_certificate(&other).is_none());
        assert!(refused_certificate(&io::Error::from(io::ErrorKind::ConnectionReset)).is_none());
    }

    #[test]
    fn reads_the_certificates_of_an_authority() {
        assert_eq!(authority_certificates(AUTHORITY).unwrap().len(), 1);
        let two = format!("{AUTHORITY}\n{AUTHORITY}");
        assert_eq!(authority_certificates(&two).unwrap().len(), 2);
        assert_eq!(
            authority_certificates("not a certificate"),
            Err(AuthorityError::NoCertificate)
        );
        let broken = AUTHORITY.replacen("MII", "!!!", 1);
        assert!(matches!(
            authority_certificates(&broken),
            Err(AuthorityError::Unreadable(_))
        ));
    }
}
