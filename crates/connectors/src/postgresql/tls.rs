//! TLS of the connections to PostgreSQL, through `rustls` and its provider
//! `aws-lc-rs` (`docs/ROADMAP-POSTGRESQL.md`, decision 11): the modes of
//! `crate::tls`, the certificate of the server checked against the
//! certificates of authority of the settings, else against those of
//! `webpki-roots` (as `mysql_async` does), its name or not; and the hash of
//! that certificate, which binds a SCRAM authentication to the TLS channel
//! (`tls-server-end-point`, RFC 5929).
//!
//! Measured on the six versions (`docs/SQL-COMPARISON.md`, section 8,
//! "Connections: TLS, authentication, cancellation"), through the prototype
//! of `bench/postgresql/src/tls.rs`.

use std::sync::Arc;

use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};
use sha2::{Digest, Sha256, Sha384, Sha512};

use crate::tls::{AuthorityError, TlsMode, TlsSettings, authority_certificates};

/// Configuration of `rustls` for the settings `tls`; `None` for
/// `TlsMode::Disable`.
///
/// # Errors
///
/// Fails when the certificate of authority of the settings cannot be read.
pub(super) fn config(tls: &TlsSettings) -> Result<Option<Arc<ClientConfig>>, AuthorityError> {
    if tls.mode == TlsMode::Disable {
        return Ok(None);
    }
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut roots = RootCertStore::empty();
    if tls.authority.is_empty() {
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    } else {
        for certificate in authority_certificates(&tls.authority)? {
            roots
                .add(certificate)
                .map_err(|error| AuthorityError::Unreadable(error.to_string()))?;
        }
    }
    let builder = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .expect("the provider of rustls knows its protocol versions");
    let config = match tls.mode {
        TlsMode::VerifyFull => builder.with_root_certificates(roots).with_no_client_auth(),
        _ => {
            let checked = (tls.mode == TlsMode::VerifyCa).then(|| {
                WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
                    .build()
                    .expect("a store of roots builds a verifier")
            });
            builder
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(Lenient { checked, provider }))
                .with_no_client_auth()
        }
    };
    Ok(Some(Arc::new(config)))
}

/// Name of the server for the handshake: its host, a name or an address.
pub(super) fn server_name(host: &str) -> Result<ServerName<'static>, Error> {
    ServerName::try_from(host.to_string()).map_err(|error| Error::General(error.to_string()))
}

/// Verifier of the modes that do not check the name of the server:
/// `prefer` and `require` (nothing checked but the signatures of the
/// handshake), `verify-ca` (the chain checked, not the name).
#[derive(Debug)]
struct Lenient {
    /// Verifier of the chain, for `verify-ca`.
    checked: Option<Arc<WebPkiServerVerifier>>,
    /// Provider whose algorithms check the signatures.
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Lenient {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let Some(checked) = &self.checked else {
            return Ok(ServerCertVerified::assertion());
        };
        match checked.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
        {
            Err(Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            )) => Ok(ServerCertVerified::assertion()),
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            certificate,
            signature,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            certificate,
            signature,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Algorithms of signature of a certificate, by the bytes of their object
/// identifier, and the hash of the channel binding each one gives: that of
/// the signature, SHA-256 for MD5 and SHA-1 (RFC 5929, section 4.1).
const SIGNATURE_HASHES: [(&[u8], Hash); 11] = [
    // md5WithRSAEncryption, sha1WithRSAEncryption, sha256WithRSAEncryption,
    // sha384WithRSAEncryption, sha512WithRSAEncryption: 1.2.840.113549.1.1.x.
    (&[42, 134, 72, 134, 247, 13, 1, 1, 4], Hash::Sha256),
    (&[42, 134, 72, 134, 247, 13, 1, 1, 5], Hash::Sha256),
    (&[42, 134, 72, 134, 247, 13, 1, 1, 11], Hash::Sha256),
    (&[42, 134, 72, 134, 247, 13, 1, 1, 12], Hash::Sha384),
    (&[42, 134, 72, 134, 247, 13, 1, 1, 13], Hash::Sha512),
    // ecdsa-with-SHA1, -SHA256, -SHA384, -SHA512: 1.2.840.10045.4.x.
    (&[42, 134, 72, 206, 61, 4, 1], Hash::Sha256),
    (&[42, 134, 72, 206, 61, 4, 3, 2], Hash::Sha256),
    (&[42, 134, 72, 206, 61, 4, 3, 3], Hash::Sha384),
    (&[42, 134, 72, 206, 61, 4, 3, 4], Hash::Sha512),
    // dsa-with-sha1, dsa-with-sha256: 1.2.840.10040.4.3, 2.16.840.1.101.3.4.3.2.
    (&[42, 134, 72, 206, 56, 4, 3], Hash::Sha256),
    (&[96, 134, 72, 1, 101, 3, 4, 3, 2], Hash::Sha256),
];

/// Hash of a channel binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hash {
    /// SHA-256.
    Sha256,
    /// SHA-384.
    Sha384,
    /// SHA-512.
    Sha512,
}

/// Data of the channel binding `tls-server-end-point` of the certificate
/// `certificate` (DER): its hash by the hash of its signature. `None` for a
/// signature without a hash of its own (Ed25519, RSASSA-PSS) or a
/// certificate that does not read: the authentication then goes without the
/// binding, as PostgreSQL computes none for it either.
pub(super) fn end_point(certificate: &[u8]) -> Option<Vec<u8>> {
    let algorithm = signature_algorithm(certificate)?;
    let hash = SIGNATURE_HASHES
        .iter()
        .find(|(known, _)| *known == algorithm)?
        .1;
    Some(match hash {
        Hash::Sha256 => Sha256::digest(certificate).to_vec(),
        Hash::Sha384 => Sha384::digest(certificate).to_vec(),
        Hash::Sha512 => Sha512::digest(certificate).to_vec(),
    })
}

/// Bytes of the object identifier of the algorithm of signature of a
/// certificate: `Certificate ::= SEQUENCE { tbsCertificate, signatureAlgorithm
/// SEQUENCE { algorithm OBJECT IDENTIFIER, ... }, signature }`.
fn signature_algorithm(certificate: &[u8]) -> Option<&[u8]> {
    let (tag, certificate, _) = element(certificate)?;
    if tag != SEQUENCE {
        return None;
    }
    let (_, _, rest) = element(certificate)?;
    let (tag, algorithm, _) = element(rest)?;
    if tag != SEQUENCE {
        return None;
    }
    let (tag, identifier, _) = element(algorithm)?;
    (tag == OBJECT_IDENTIFIER).then_some(identifier)
}

/// Tag of a DER `SEQUENCE`.
const SEQUENCE: u8 = 0x30;

/// Tag of a DER `OBJECT IDENTIFIER`.
const OBJECT_IDENTIFIER: u8 = 0x06;

/// First DER element of `bytes`: its tag, its content and the bytes after
/// it; `None` when the bytes do not hold one.
fn element(bytes: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = bytes.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7F);
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let (digits, rest) = rest.split_at(count);
        let length = digits
            .iter()
            .fold(0usize, |length, &digit| (length << 8) | usize::from(digit));
        (length, rest)
    };
    if rest.len() < length {
        return None;
    }
    let (content, rest) = rest.split_at(length);
    Some((tag, content, rest))
}

#[cfg(test)]
mod tests {
    use rustls::pki_types::pem::PemObject;

    use super::*;

    /// A certificate of authority, self-signed, made for the tests.
    const AUTHORITY: &str = include_str!("../../../../tests/fixtures/tls/authority.pem");

    #[test]
    fn hashes_a_certificate_by_the_hash_of_its_signature() {
        let certificate = CertificateDer::from_pem_slice(AUTHORITY.as_bytes()).unwrap();
        let algorithm = signature_algorithm(&certificate).unwrap();
        let hash = SIGNATURE_HASHES
            .iter()
            .find(|(known, _)| *known == algorithm)
            .map(|(_, hash)| *hash);
        let binding = end_point(&certificate);
        match hash {
            Some(Hash::Sha256) => assert_eq!(binding.unwrap().len(), 32),
            Some(Hash::Sha384) => assert_eq!(binding.unwrap().len(), 48),
            Some(Hash::Sha512) => assert_eq!(binding.unwrap().len(), 64),
            None => assert_eq!(binding, None),
        }
        assert_eq!(end_point(b"not a certificate"), None);
        assert_eq!(end_point(&[]), None);
    }

    #[test]
    fn configures_each_mode() {
        let settings = |mode, authority: &str| TlsSettings {
            mode,
            authority: authority.to_string(),
        };
        assert!(config(&settings(TlsMode::Disable, "")).unwrap().is_none());
        for mode in [
            TlsMode::Prefer,
            TlsMode::Require,
            TlsMode::VerifyCa,
            TlsMode::VerifyFull,
        ] {
            assert!(config(&settings(mode, "")).unwrap().is_some());
            assert!(config(&settings(mode, AUTHORITY)).unwrap().is_some());
        }
        assert!(config(&settings(TlsMode::VerifyFull, "not a certificate")).is_err());
    }
}
